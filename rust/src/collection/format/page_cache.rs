use super::{Page, PageId};
use alloc::boxed::Box;
use core::fmt;
use std::collections::{BTreeMap, HashMap};

/// 最近使ったページから順に残す、ページの LRU キャッシュ。disk では、まだファイルに書いていないページも預かる。
///
/// 書いたページの中身はファイルと同じに保つ。disk でページを変えるのは書き込みと切り詰めだけで、どちらも
/// `PagedFile` がここへ伝えるので、別に無効化しなくてよい。
#[derive(Default)]
pub(crate) struct PageCache {
    /// ページと、最後に使った時刻。
    pages: HashMap<PageId, (Box<Page>, u64)>,
    /// 最後に使った時刻からページへの対応。先頭が最も古い。
    recency: BTreeMap<u64, PageId>,
    /// 次に使う時刻。使うたびに増やす。
    clock: u64,
    /// まだファイルに書いていないページ。書くか捨てるまで、[`CAPACITY`](Self::CAPACITY) を超えても追い出さない。
    staged: HashMap<PageId, Box<Page>>,
}

impl PageCache {
    /// 残すページ数の上限（16 MiB）。
    const CAPACITY: usize = 4096;
    /// 預かるページ数の上限（64 MiB）。
    const STAGED_CAPACITY: usize = 16384;

    /// `id` のページの写し。書いたページなら最近使ったものにする。
    pub(crate) fn get(&mut self, id: PageId) -> Option<Box<Page>> {
        if let Some(page) = self.staged.get(&id) {
            return Some(page.clone());
        }
        let (page, used) = self.pages.get_mut(&id)?;
        self.recency.remove(used);
        *used = self.clock;
        self.recency.insert(self.clock, id);
        self.clock += 1;
        Some(page.clone())
    }

    /// `id` のページを、ファイルに書いた `page` にし、最近使ったものにする。上限を超えたら最も古いページを捨てる。
    pub(crate) fn insert(&mut self, id: PageId, page: Box<Page>) {
        self.staged.remove(&id);
        if let Some((_, used)) = self.pages.insert(id, (page, self.clock)) {
            self.recency.remove(&used);
        }
        self.recency.insert(self.clock, id);
        self.clock += 1;
        if self.pages.len() > Self::CAPACITY
            && let Some((_, oldest)) = self.recency.pop_first()
        {
            self.pages.remove(&oldest);
        }
    }
}

#[cfg(feature = "disk")]
impl PageCache {
    /// まだファイルに書いていない `page` を `id` のページとして預かる。
    pub(crate) fn stage(&mut self, id: PageId, page: Box<Page>) {
        self.staged.insert(id, page);
    }

    /// 預かっている `id` のページ。
    pub(crate) fn staged(&self, id: PageId) -> Option<&Page> {
        self.staged.get(&id).map(|page| &**page)
    }

    /// 預かっているページが上限に達したか。
    pub(crate) fn is_staged_full(&self) -> bool {
        self.staged.len() >= Self::STAGED_CAPACITY
    }

    /// 預かっているページをすべて捨てる。
    pub(crate) fn discard_staged(&mut self) {
        self.staged.clear();
    }

    /// 先頭の `len` ページより後ろを捨てる。
    pub(crate) fn truncate(&mut self, len: u64) {
        self.pages.retain(|id, _| id.0 < len);
        self.recency.retain(|_, id| id.0 < len);
    }
}

impl fmt::Debug for PageCache {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PageCache")
            .field("len", &self.pages.len())
            .field("staged", &self.staged.len())
            .finish_non_exhaustive()
    }
}
