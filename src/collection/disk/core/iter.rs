use super::{FlexTreeCore, leaves::Leaves};
use crate::collection::disk::{DiskValue, io::PagedFile};
use crate::{Error, FlexId};
use core::{fmt, iter::FusedIterator, marker::PhantomData};

/// 値を持つ領域と値の組 `(FlexId, V)` を、ページ単位で同期的に読み出しながら返すイテレーター。
///
/// [`IdIter::flex_ids`](crate::collection::IdIter::flex_ids) で取り出せる。
pub struct Iter<'a, V> {
    file: &'a PagedFile,
    leaves: Leaves,
    value: PhantomData<fn() -> V>,
}

impl<'a, V> Iter<'a, V> {
    pub(super) fn new(tree: &'a FlexTreeCore<V>) -> Self {
        Iter {
            file: &tree.file,
            leaves: Leaves::new(tree.roots, |_| true),
            value: PhantomData,
        }
    }
}

impl<V: DiskValue> Iterator for Iter<'_, V> {
    type Item = Result<(FlexId, V), Error>;

    fn next(&mut self) -> Option<Self::Item> {
        let entry = self
            .leaves
            .next_sync(|_| true, |ids| self.file.read_many_sync(ids))?
            .and_then(|(id, value)| Ok((id, V::decode(value.as_bytes())?)))
            .map_err(Error::from);
        if entry.is_err() {
            self.leaves.stop();
        }
        Some(entry)
    }
}

impl<V: DiskValue> FusedIterator for Iter<'_, V> {}

impl<V> fmt::Debug for Iter<'_, V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Iter").finish_non_exhaustive()
    }
}
