use crate::error::DiskError;
use alloc::{boxed::Box, vec::Vec};
use compio::{buf::IoBuf, buf::IoBufMut, buf::SetLen, io::AsyncReadAt, io::AsyncWriteAtExt};
use compio::{fs::File, fs::OpenOptions, runtime::Runtime};
use std::{io, mem::MaybeUninit, path::Path, thread};
use zerocopy::{FromZeros, Immutable, IntoBytes, KnownLayout, TryFromBytes};

/// ファイル先頭からの 0 始まりのページ番号。
#[repr(transparent)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct PageId(pub(crate) u64);

#[repr(C, align(4096))]
#[derive(FromZeros)]
pub(crate) struct Page([u8; Page::SIZE]);

const _: () = assert!(align_of::<Page>() == Page::SIZE);

impl Page {
    pub(crate) const SIZE: usize = 4096;

    /// 中身に使えるバイト長。末尾の 4 バイトは CRC32C チェックサム。
    pub(crate) const CAPACITY: usize = Self::SIZE - size_of::<u32>();

    pub(crate) fn new() -> Box<Self> {
        Self::new_box_zeroed().unwrap_or_else(|_| {
            alloc::alloc::handle_alloc_error(core::alloc::Layout::new::<Self>())
        })
    }

    /// 先頭に `value` を書き、残りをゼロ埋めし、末尾にチェックサムを付与したページを生成する。
    pub(crate) fn of<T: IntoBytes + Immutable>(value: &T) -> Box<Self> {
        const { assert!(size_of::<T>() <= Page::CAPACITY) };
        let bytes = value.as_bytes();
        let mut page = Self::new();
        page.0[..bytes.len()].copy_from_slice(bytes);
        let checksum = page.checksum();
        page.0[Self::CAPACITY..].copy_from_slice(&checksum.to_be_bytes());
        page
    }

    /// 先頭を `T` として読み取る。チェックサムが一致しないか、`T` として不正なビット列ならエラーを返す。
    pub(crate) fn try_head_as<T: TryFromBytes + KnownLayout + Immutable>(
        &self,
    ) -> Result<&T, DiskError> {
        const { assert!(size_of::<T>() <= Page::CAPACITY) };

        if self.0[Self::CAPACITY..] != self.checksum().to_be_bytes() {
            return Err(DiskError::Corrupt);
        }
        T::try_ref_from_prefix(&self.0[..Self::CAPACITY])
            .map(|(head, _)| head)
            .map_err(|_| DiskError::Corrupt)
    }

    /// `id` が示すページのファイル上の位置。
    fn offset(id: PageId) -> u64 {
        id.0 * Page::SIZE as u64
    }

    fn checksum(&self) -> u32 {
        crc32c::crc32c(&self.0[..Self::CAPACITY])
    }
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
#[derive(Debug)]
pub(crate) struct PagedFile {
    requests: flume::Sender<Request>,
    /// 割り当て済みのページ数。開いた時点のファイルのページ数（末尾の半端なページも1ページと数える）から始まり、
    /// 書く前の割り当てでも増える。
    len: u64,
    /// 専用スレッド。drop で終わるのを待つために持ち、待ったら [`None`] にする。
    worker: Option<thread::JoinHandle<()>>,
}

impl PagedFile {
    /// ファイルを開いて排他ロックをかける。存在しなければ空のファイルを作る。
    ///
    /// ほかのハンドルが開いていれば [`DiskError::Locked`] を返す。
    pub(crate) async fn open(path: impl AsRef<Path>) -> Result<Self, DiskError> {
        let path = path.as_ref().to_path_buf();
        let (requests, receiver) = flume::unbounded();
        let (opened, ready) = flume::bounded(1);
        let worker = thread::Builder::new()
            .name("spatial-id-disk".into())
            .spawn(move || Self::serve(&path, opened, receiver))?;
        let len = ready
            .recv_async()
            .await
            .map_err(|_| DiskError::WorkerStopped)?
            .map_err(|err| match err.kind() {
                io::ErrorKind::WouldBlock => DiskError::Locked,
                _ => err.into(),
            })?;
        Ok(PagedFile {
            requests,
            len,
            worker: Some(worker),
        })
    }

    pub(crate) fn len(&self) -> u64 {
        self.len
    }

    /// 先頭の `len` ページを割り当て済みにする。
    pub(crate) fn reserve(&mut self, len: u64) {
        self.len = self.len.max(len);
    }

    /// 末尾に 1 ページを割り当てる。
    pub(crate) fn alloc(&mut self) -> PageId {
        let id = PageId(self.len);
        self.len += 1;
        id
    }

    /// `id` が示すページを読み出す。
    pub(crate) async fn read(&self, id: PageId) -> Result<Box<Page>, DiskError> {
        if id.0 >= self.len {
            return Err(DiskError::Corrupt);
        }
        self.call(|reply| Request::Read { id, reply }).await
    }

    /// `ids` が示すページを、`ids` の順に読み出す。
    ///
    /// 要求をすべて送ってから応答を待つので、各ページの読み込みは並行に進む。
    pub(crate) async fn read_many(&self, ids: &[PageId]) -> Result<Vec<Box<Page>>, DiskError> {
        let mut pages = Vec::with_capacity(ids.len());
        for response in self.send_reads(ids)? {
            pages.push(Self::receive(response).await?);
        }
        Ok(pages)
    }

    /// [`read_many`](Self::read_many) と同じだが、応答を待つ間は呼び出したスレッドを止める。
    pub(crate) fn read_many_sync(&self, ids: &[PageId]) -> Result<Vec<Box<Page>>, DiskError> {
        self.send_reads(ids)?
            .into_iter()
            .map(|response| Ok(response.recv().map_err(|_| DiskError::WorkerStopped)??))
            .collect()
    }

    /// `ids` が示すページの読み込みをすべて専用スレッドへ送り、応答を待つ受け口を `ids` の順に返す。
    fn send_reads(&self, ids: &[PageId]) -> Result<Vec<Response<Box<Page>>>, DiskError> {
        if ids.iter().any(|id| id.0 >= self.len) {
            return Err(DiskError::Corrupt);
        }
        ids.iter()
            .map(|&id| self.send(|reply| Request::Read { id, reply }))
            .collect()
    }

    /// 割り当て済みの `id` が示すページに書く。ファイルの末尾より先なら、ファイルを伸ばす。
    pub(crate) async fn write(&self, id: PageId, page: Box<Page>) -> Result<(), DiskError> {
        debug_assert!(id.0 < self.len);
        self.call(|reply| Request::Write { id, page, reply }).await
    }

    /// ファイルを先頭の `len` ページに切り詰める。
    ///
    /// 切り詰めは永続化を待たない。落ちて切り詰めが消えても、残るのはどこからも辿られないページだけになる。
    pub(crate) async fn truncate(&mut self, len: u64) -> Result<(), DiskError> {
        self.call(|reply| Request::Truncate { len, reply }).await?;
        self.len = len;
        Ok(())
    }

    /// ここまでに書いたページを永続化する。
    pub(crate) async fn sync(&self) -> Result<(), DiskError> {
        self.call(Request::Sync).await
    }

    /// ファイルを閉じ、専用スレッドを止める。閉じる際のエラーが要らなければ drop するだけでよい。
    pub(crate) async fn close(self) -> Result<(), DiskError> {
        self.call(Request::Close).await
    }

    /// 要求を専用スレッドへ送り、応答を待つ。
    async fn call<T>(&self, request: impl FnOnce(Reply<T>) -> Request) -> Result<T, DiskError> {
        Self::receive(self.send(request)?).await
    }

    /// 要求を専用スレッドへ送り、応答を待つ受け口を返す。
    fn send<T>(&self, request: impl FnOnce(Reply<T>) -> Request) -> Result<Response<T>, DiskError> {
        let (reply, response) = flume::bounded(1);
        self.requests
            .send(request(reply))
            .map_err(|_| DiskError::WorkerStopped)?;
        Ok(response)
    }

    /// [`send`](Self::send) で送った要求の応答を待つ。
    async fn receive<T>(response: Response<T>) -> Result<T, DiskError> {
        Ok(response
            .recv_async()
            .await
            .map_err(|_| DiskError::WorkerStopped)??)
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

    /// ページ `id` を読む。EOF で途切れた分はゼロのまま残るので、チェックサムが合わずに [`DiskError::Corrupt`] になる。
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

    fn serve(path: &Path, opened: Reply<u64>, requests: flume::Receiver<Request>) {
        let runtime = match Runtime::new() {
            Ok(runtime) => runtime,
            Err(err) => {
                let _ = opened.send(Err(err));
                return;
            }
        };
        let result = runtime.block_on(async {
            let mut file = Self::open_locked(path).await?;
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
                    Request::Write { id, page, reply } => {
                        let _ = reply.send(file.write_all_at(page, Page::offset(id)).await.0);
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
    Truncate {
        len: u64,
        reply: Reply<()>,
    },
    Sync(Reply<()>),
    Close(Reply<()>),
}
