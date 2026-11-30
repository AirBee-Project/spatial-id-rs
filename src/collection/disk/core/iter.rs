use super::FlexTreeCore;
use crate::collection::disk::io::PagedFile;
use crate::collection::format::{DiskValue, Leaves};
use crate::id::flex_id::ops::OverlapTargets;
use crate::{Error, FlexId};
use core::{fmt, iter::FusedIterator, marker::PhantomData};

/// 値を持つ領域と値の組 `(FlexId, V)` を、ページ単位で同期的に読み出しながら返すイテレーター。
///
/// [`SpatialIdIter::flex_ids`](crate::collection::SpatialIdIter::flex_ids) で取り出せる。
pub struct Iter<'a, V> {
    file: &'a PagedFile,
    leaves: Leaves,
    /// 辿る領域。[`None`] なら全ての領域を辿る。
    targets: Option<OverlapTargets>,
    value: PhantomData<fn() -> V>,
}

impl<'a, V> Iter<'a, V> {
    /// `targets` のいずれかと重なる領域だけを辿る。[`None`] なら全ての領域を辿る。
    pub(super) fn new(tree: &'a FlexTreeCore<V>, targets: Option<OverlapTargets>) -> Self {
        let allow = |region: &FlexId| targets.as_ref().is_none_or(|t| t.matches(region));
        Iter {
            file: &tree.file,
            leaves: Leaves::new(tree.roots, allow),
            targets,
            value: PhantomData,
        }
    }
}

impl<V: DiskValue> Iterator for Iter<'_, V> {
    type Item = Result<(FlexId, V), Error>;

    fn next(&mut self) -> Option<Self::Item> {
        let entry = self
            .leaves
            .next_sync(
                |region| self.targets.as_ref().is_none_or(|t| t.matches(region)),
                |ids| self.file.read_many_sync(ids),
            )?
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
