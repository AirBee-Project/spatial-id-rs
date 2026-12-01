use crate::collection::format::PageCache;
use crate::collection::format::{Page, PageId};
use crate::error::StorageError;
use alloc::{boxed::Box, vec::Vec};
use compio::{buf::IoBuf, buf::IoBufMut, buf::SetLen, io::AsyncReadAt, io::AsyncWriteAtExt};
use compio::{fs::File, fs::OpenOptions, runtime::Runtime};
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::{io, mem::MaybeUninit, path::Path, thread};

/// ファイルへの I/O の累計。
///
/// 回数は開いてからの累計なので、操作の前後で差を取れば、その操作の I/O を数えられる。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct IoStats {
    /// ファイルから読んだページ数。キャッシュから返したページは数えない。
    pub page_reads: u64,
    /// ファイルを読まずにキャッシュから返したページ数。
    pub cache_hits: u64,
    /// 書いたページ数。
    pub page_writes: u64,
    /// 書いたページを永続化した回数。
    pub syncs: u64,
    /// I/O を担うスレッドへ要求を送り、応答を待った回数。まとめて送って一度に待った要求は1回と数える。
    pub round_trips: u64,
}

impl IoBuf for Page {
    fn as_init(&self) -> &[u8] {
        &self.0
    }
}

impl IoBufMut for Page {
    fn as_uninit(&mut self) -> &mut [MaybeUninit<u8>] {
        self.0.as_uninit()
    }
}

impl SetLen for Page {
    unsafe fn set_len(&mut self, len: usize) {
        debug_assert!(len <= Self::SIZE);
    }
}

/// ページ単位で読み書きするファイル。
///
/// I/O は専用スレッドで動く compio ランタイム（io_uring / IOCP）が担うため、呼び出し側の非同期ランタイムは問わない。
/// `O_DIRECT` で開いて OS のページキャッシュを通さない代わりに、読み書きしたページを [`PageCache`] に残す。
#[derive(Debug)]
pub(crate) struct PagedFile {
    requests: flume::Sender<Request>,
    /// 割り当て済みのページ数。開いた時点のファイルのページ数（末尾の半端なページも1ページと数える）から始まり、
    /// 書く前の割り当てでも増える。
    // 読み出しでも &self のままページを割り当てるので、原子的に数える
    len: AtomicU64,
    /// 専用スレッド。drop で終わるのを待つために持ち、待ったら [`None`] にする。
    worker: Option<thread::JoinHandle<()>>,
    // 読み出しは &self なので、マップと集合を Sync に保ったまま書き換えられるよう Mutex に入れる
    cache: Mutex<PageCache>,
    // 読み書きは &self で数えるが、Cell にするとマップと集合が Sync でなくなるので原子的に数える
    page_reads: AtomicU64,
    cache_hits: AtomicU64,
    page_writes: AtomicU64,
    syncs: AtomicU64,
    round_trips: AtomicU64,
}

impl PagedFile {
    /// ファイルを開いて排他ロックをかける。存在しなければ空のファイルを作る。
    ///
    /// ほかのハンドルが開いていれば [`StorageError::Locked`] を返す。
    pub(crate) async fn open(path: impl AsRef<Path>) -> Result<Self, StorageError> {
        let path = path.as_ref().to_path_buf();
        let (requests, receiver) = flume::unbounded();
        let (opened, ready) = flume::bounded(1);
        let worker = thread::Builder::new()
            .name("spatial-id-disk".into())
            .spawn(move || Self::serve(&path, opened, receiver))?;
        let len = ready
            .recv_async()
            .await
            .map_err(|_| StorageError::WorkerStopped)?
            .map_err(|err| match err.kind() {
                io::ErrorKind::WouldBlock => StorageError::Locked,
                _ => err.into(),
            })?;
        Ok(PagedFile {
            requests,
            len: AtomicU64::new(len),
            worker: Some(worker),
            cache: Mutex::default(),
            page_reads: AtomicU64::new(0),
            cache_hits: AtomicU64::new(0),
            page_writes: AtomicU64::new(0),
            syncs: AtomicU64::new(0),
            round_trips: AtomicU64::new(0),
        })
    }

    pub(crate) fn len(&self) -> u64 {
        self.len.load(Relaxed)
    }

    pub(crate) fn stats(&self) -> IoStats {
        IoStats {
            page_reads: self.page_reads.load(Relaxed),
            cache_hits: self.cache_hits.load(Relaxed),
            page_writes: self.page_writes.load(Relaxed),
            syncs: self.syncs.load(Relaxed),
            round_trips: self.round_trips.load(Relaxed),
        }
    }

    /// 先頭の `len` ページを割り当て済みにする。
    pub(crate) fn reserve(&mut self, len: u64) {
        self.len.fetch_max(len, Relaxed);
    }

    /// 末尾に 1 ページを割り当てる。
    pub(crate) fn alloc(&self) -> PageId {
        PageId(self.len.fetch_add(1, Relaxed))
    }

    /// `id` が示すページを読み出す。
    pub(crate) async fn read(&self, id: PageId) -> Result<Box<Page>, StorageError> {
        let mut pages = self.read_many(&[id]).await?;
        Ok(pages.pop().expect("1ページを求めたので1ページ返る"))
    }

    /// `ids` が示すページを、`ids` の順に読み出す。
    ///
    /// キャッシュにないページの要求をすべて送ってから応答を待つので、各ページの読み込みは並行に進む。
    pub(crate) async fn read_many(&self, ids: &[PageId]) -> Result<Vec<Box<Page>>, StorageError> {
        let (mut pages, responses) = self.send_reads(ids)?;
        let misses = ids
            .iter()
            .zip(&mut pages)
            .filter(|(_, page)| page.is_none());
        for ((&id, page), response) in misses.zip(responses) {
            *page = Some(self.remember(id, Self::receive(response).await?));
        }
        Ok(pages.into_iter().flatten().collect())
    }

    /// [`read_many`](Self::read_many) と同じだが、応答を待つ間は呼び出したスレッドを止める。
    pub(crate) fn read_many_sync(&self, ids: &[PageId]) -> Result<Vec<Box<Page>>, StorageError> {
        let (mut pages, responses) = self.send_reads(ids)?;
        let misses = ids
            .iter()
            .zip(&mut pages)
            .filter(|(_, page)| page.is_none());
        for ((&id, page), response) in misses.zip(responses) {
            let read = response.recv().map_err(|_| StorageError::WorkerStopped)??;
            *page = Some(self.remember(id, read));
        }
        Ok(pages.into_iter().flatten().collect())
    }

    /// `ids` が示すページをキャッシュから `ids` の順に取り出し、キャッシュにないページは [`None`] にして返す。
    /// [`None`] のページの読み込みは専用スレッドへ送り、応答を待つ受け口を同じ順に添える。
    fn send_reads(&self, ids: &[PageId]) -> Result<CachedOrPending, StorageError> {
        if ids.iter().any(|id| id.0 >= self.len()) {
            return Err(StorageError::Corrupt);
        }
        let cached: Vec<_> = {
            let mut cache = self.cache();
            ids.iter().map(|&id| cache.get(id)).collect()
        };
        let misses: Vec<_> = ids
            .iter()
            .zip(&cached)
            .filter(|(_, page)| page.is_none())
            .map(|(&id, _)| id)
            .collect();
        self.cache_hits
            .fetch_add((ids.len() - misses.len()) as u64, Relaxed);
        if !misses.is_empty() {
            // 呼び出し側は送ったすべての応答を待つので、まとめて1回の往復と数える
            self.page_reads.fetch_add(misses.len() as u64, Relaxed);
            self.round_trips.fetch_add(1, Relaxed);
        }
        let responses = misses
            .into_iter()
            .map(|id| self.send(|reply| Request::Read { id, reply }))
            .collect::<Result<_, _>>()?;
        Ok((cached, responses))
    }

    /// ファイルから読んだ `id` のページをキャッシュに写して返す。
    fn remember(&self, id: PageId, page: Box<Page>) -> Box<Page> {
        self.cache().insert(id, page.clone());
        page
    }

    /// 割り当て済みの `id` が示すページを、ファイルに書かずに預ける。預けたページは書いたページと同じように読める。
    pub(crate) fn stage(&self, id: PageId, page: Box<Page>) {
        debug_assert!(id.0 < self.len());
        self.cache().stage(id, page);
    }

    /// `id` が示すページを預かっているか。
    pub(crate) fn is_staged(&self, id: PageId) -> bool {
        self.cache().staged(id).is_some()
    }

    /// 預かっているページが上限に達したか。
    pub(crate) fn is_staged_full(&self) -> bool {
        self.cache().is_staged_full()
    }

    /// 預かっているページのうち `ids` をまとめて書き、残りは捨てる。割り当ては戻さない。
    ///
    /// 書き込みをすべて送ってから応答を待つので、各ページの書き込みは並行に進む。
    pub(crate) async fn flush(&self, ids: &[PageId]) -> Result<(), StorageError> {
        let pages: Vec<Box<Page>> = {
            let cache = self.cache();
            let staged = |id| cache.staged(id).expect("預かっているページだけを書く");
            ids.iter().map(|&id| Box::new(staged(id).clone())).collect()
        };
        if !ids.is_empty() {
            let len = self.len();
            self.call(|reply| Request::Allocate { len, reply }).await?;
            self.page_writes.fetch_add(ids.len() as u64, Relaxed);
            self.round_trips.fetch_add(1, Relaxed);
        }
        let responses = ids
            .iter()
            .zip(&pages)
            .map(|(&id, page)| {
                let page = page.clone();
                self.send(|reply| Request::Write { id, page, reply })
            })
            .collect::<Result<Vec<_>, _>>()?;
        for ((&id, page), response) in ids.iter().zip(pages).zip(responses) {
            Self::receive(response).await?;
            self.cache().insert(id, page);
        }
        self.cache().discard_staged();
        Ok(())
    }

    /// 預かっているページをすべて捨て、割り当てを先頭の `len` ページに戻す。
    pub(crate) fn discard(&mut self, len: u64) {
        self.cache().discard_staged();
        *self.len.get_mut() = len;
    }

    /// 割り当て済みの `id` が示すページに書く。ファイルの末尾より先なら、ファイルを伸ばす。
    pub(crate) async fn write(&self, id: PageId, page: Box<Page>) -> Result<(), StorageError> {
        debug_assert!(id.0 < self.len());
        self.page_writes.fetch_add(1, Relaxed);
        let written = page.clone();
        self.call(|reply| Request::Write { id, page, reply })
            .await?;
        // 書けなかったページを残すと、ファイルとは違う中身を読み出してしまうので、書けてから残す
        self.cache().insert(id, written);
        Ok(())
    }

    /// ファイルを先頭の `len` ページに切り詰め、預かっているページを捨てる。
    ///
    /// 切り詰めは永続化を待たない。落ちて切り詰めが消えても、残るのはどこからも辿られないページだけになる。
    pub(crate) async fn truncate(&mut self, len: u64) -> Result<(), StorageError> {
        self.call(|reply| Request::Truncate { len, reply }).await?;
        self.cache().truncate(len);
        self.discard(len);
        Ok(())
    }

    fn cache(&self) -> MutexGuard<'_, PageCache> {
        // 残すのはファイルに書けたか読めたページだけで、操作の途中で panic しても違う中身は残らないので、毒されていても使い続ける
        self.cache.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// ここまでに書いたページを永続化する。
    pub(crate) async fn sync(&self) -> Result<(), StorageError> {
        self.syncs.fetch_add(1, Relaxed);
        self.call(Request::Sync).await
    }

    /// ファイルを閉じ、専用スレッドを止める。閉じる際のエラーが要らなければ drop するだけでよい。
    pub(crate) async fn close(self) -> Result<(), StorageError> {
        self.call(Request::Close).await
    }

    /// 要求を専用スレッドへ送り、応答を待つ。
    async fn call<T>(&self, request: impl FnOnce(Reply<T>) -> Request) -> Result<T, StorageError> {
        self.round_trips.fetch_add(1, Relaxed);
        Self::receive(self.send(request)?).await
    }

    /// 要求を専用スレッドへ送り、応答を待つ受け口を返す。
    fn send<T>(
        &self,
        request: impl FnOnce(Reply<T>) -> Request,
    ) -> Result<Response<T>, StorageError> {
        let (reply, response) = flume::bounded(1);
        self.requests
            .send(request(reply))
            .map_err(|_| StorageError::WorkerStopped)?;
        Ok(response)
    }

    /// [`send`](Self::send) で送った要求の応答を待つ。
    async fn receive<T>(response: Response<T>) -> Result<T, StorageError> {
        Ok(response
            .recv_async()
            .await
            .map_err(|_| StorageError::WorkerStopped)??)
    }

    async fn open_locked(path: &Path) -> io::Result<File> {
        let mut buffered = OpenOptions::new();
        buffered.read(true).write(true).create(true);
        // compio は IOCP 用に FILE_FLAG_OVERLAPPED で開くので、LockFileEx が非同期に完了しうる。
        // ロックを取る代わりに共有を許さずに開き、ほかのハンドルからは開けなくする
        #[cfg(windows)]
        buffered.share_mode(0);
        #[allow(unused_mut)]
        let mut direct = buffered.clone();
        #[cfg(all(unix, not(target_vendor = "apple")))]
        direct.custom_flags(libc::O_DIRECT);

        #[cfg(windows)]
        direct.custom_flags(windows_sys::Win32::Storage::FileSystem::FILE_FLAG_NO_BUFFERING);
        let opened = match direct.open(path).await {
            // Linux 6.6 より前の tmpfs などは O_DIRECT を受け付けず EINVAL を返す。
            // ページ単位の読み書きも sync による永続化も通常の I/O で保てるので、ページキャッシュを通すだけになる
            Err(err) if err.kind() == io::ErrorKind::InvalidInput => buffered.open(path).await,
            result => result,
        };
        #[cfg(windows)]
        let opened = opened.map_err(|err| {
            let sharing_violation = windows_sys::Win32::Foundation::ERROR_SHARING_VIOLATION as i32;
            if err.raw_os_error() == Some(sharing_violation) {
                io::ErrorKind::WouldBlock.into()
            } else {
                err
            }
        });
        let file = opened?;

        #[cfg(target_vendor = "apple")]
        {
            use std::os::fd::AsRawFd;
            if unsafe { libc::fcntl(file.as_raw_fd(), libc::F_NOCACHE, 1) } == -1 {
                return Err(io::Error::last_os_error());
            }
        }

        #[cfg(unix)]
        {
            use std::os::fd::{AsFd, AsRawFd, FromRawFd};
            use std::{fs::TryLockError, mem::ManuallyDrop};
            let borrowed =
                ManuallyDrop::new(unsafe { std::fs::File::from_raw_fd(file.as_fd().as_raw_fd()) });
            borrowed.try_lock().map_err(|err| match err {
                TryLockError::WouldBlock => io::ErrorKind::WouldBlock.into(),
                TryLockError::Error(err) => err,
            })?;
        }

        Ok(file)
    }

    /// ページ `id` を読む。EOF で途切れた分はゼロのまま残るので、チェックサムが合わずに [`StorageError::Corrupt`] になる。
    async fn read_page(file: &File, id: PageId) -> io::Result<Box<Page>> {
        let mut page = Page::new();
        let mut filled = 0;
        // 続きだけを読み足すと、O_DIRECT では位置と長さがページ境界からずれて EINVAL になる。
        // 短く返ったらページ全体を読み直し、読めた長さが増えなくなったら EOF とみなす
        loop {
            let (read, buf) = file.read_at(page, Page::offset(id)).await.into();
            page = buf;
            let read = read?;
            if read == Page::SIZE || read <= filled {
                return Ok(page);
            }
            filled = read;
        }
    }

    /// ファイルの先頭 `len` ページの領域を確保する。ファイルがそれより大きければ何もしない。
    async fn allocate(file: &File, len: u64) -> io::Result<()> {
        let size = len * Page::SIZE as u64;
        let current = file.metadata().await?.len();
        if size <= current {
            return Ok(());
        }
        // O_DIRECT でファイルの末尾より先や穴へ書くと、ext4 などでは並行に送っても1件ずつ順に進む。
        // ブロックを先に確保しておけば、書き込みが並行に進む
        #[cfg(target_os = "linux")]
        {
            use std::os::fd::{AsFd, AsRawFd};
            let fd = file.as_fd().as_raw_fd();
            let (offset, added) = (current as libc::off_t, (size - current) as libc::off_t);
            if unsafe { libc::fallocate(fd, 0, offset, added) } == 0 {
                return Ok(());
            }
            let err = io::Error::last_os_error();
            // 確保できないファイルシステムでは、伸ばすだけにする
            if err.raw_os_error() != Some(libc::EOPNOTSUPP) {
                return Err(err);
            }
        }
        file.set_len(size).await
    }

    fn serve(path: &Path, opened: Reply<u64>, requests: flume::Receiver<Request>) {
        let runtime = match Runtime::new() {
            Ok(runtime) => runtime,
            Err(err) => {
                let _ = opened.send(Err(err));
                return;
            }
        };
        let result = runtime.block_on(async {
            let file = Self::open_locked(path).await?;
            let len = match file.metadata().await {
                Ok(metadata) => metadata.len().div_ceil(Page::SIZE as u64),
                Err(err) => {
                    let _ = file.close().await;
                    return Err(err);
                }
            };
            let _ = opened.send(Ok(len));

            while let Ok(request) = requests.recv_async().await {
                match request {
                    Request::Read { id, reply } => {
                        let file = file.clone();
                        compio::runtime::spawn(async move {
                            let _ = reply.send(Self::read_page(&file, id).await);
                        })
                        .detach();
                    }
                    // 呼び出し側は書き込みの応答を待ってから sync や切り詰めを送るので、書き込み同士は並行に進めてよい
                    Request::Write { id, page, reply } => {
                        let mut file = file.clone();
                        compio::runtime::spawn(async move {
                            let _ = reply.send(file.write_all_at(page, Page::offset(id)).await.0);
                        })
                        .detach();
                    }
                    Request::Allocate { len, reply } => {
                        let _ = reply.send(Self::allocate(&file, len).await);
                    }
                    Request::Truncate { len, reply } => {
                        let _ = reply.send(file.set_len(len * Page::SIZE as u64).await);
                    }
                    Request::Sync(reply) => {
                        let _ = reply.send(file.sync_data().await);
                    }
                    Request::Close(reply) => {
                        let _ = reply.send(file.close().await);
                        return Ok(());
                    }
                }
            }
            let _ = file.close().await;
            Ok(())
        });
        // 開けなかったことは、開きかけたファイルをランタイムごと片付けてから伝える。
        // 先に伝えると、呼び出し側がすぐに開き直したときにまだロックが残っていて Locked になる
        drop(runtime);
        if let Err(err) = result {
            let _ = opened.send(Err(err));
        }
    }
}

impl Drop for PagedFile {
    fn drop(&mut self) {
        let _ = self.send(Request::Close);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

type Reply<T> = flume::Sender<io::Result<T>>;
type Response<T> = flume::Receiver<io::Result<T>>;
/// [`PagedFile::send_reads`] が返す、キャッシュから取り出したページと、なかったページの応答の受け口。
type CachedOrPending = (Vec<Option<Box<Page>>>, Vec<Response<Box<Page>>>);

enum Request {
    Read {
        id: PageId,
        reply: Reply<Box<Page>>,
    },
    Write {
        id: PageId,
        page: Box<Page>,
        reply: Reply<()>,
    },
    Allocate {
        len: u64,
        reply: Reply<()>,
    },
    Truncate {
        len: u64,
        reply: Reply<()>,
    },
    Sync(Reply<()>),
    Close(Reply<()>),
}
