use super::FlexTreeCore;
use crate::collection::format::{DiskValue, Leaves};
use crate::id::flex_id::ops::OverlapTargets;
use crate::{Error, FlexId};
use core::{fmt, iter::FusedIterator, marker::PhantomData};

/// 値を持つ領域と値の組 `(FlexId, V)` を、ページ単位で同期的に読み出しながら返すイテレーター。
///
/// [`SpatialIdIter::flex_ids`](crate::collection::SpatialIdIter::flex_ids) で取り出せる。
pub struct Iter<'a, V> {
    tree: &'a FlexTreeCore<V>,
    /// 辿っている途中の状態。最初の [`next`](Iterator::next) で作る。
    leaves: Option<Leaves>,
    /// 辿る領域。[`None`] なら全ての領域を辿る。
    targets: Option<OverlapTargets>,
    value: PhantomData<fn() -> V>,
}

impl<'a, V> Iter<'a, V> {
    /// `targets` のいずれかと重なる領域だけを辿る。[`None`] なら全ての領域を辿る。
    pub(super) fn new(tree: &'a FlexTreeCore<V>, targets: Option<OverlapTargets>) -> Self {
        Iter {
            tree,
            leaves: None,
            targets,
            value: PhantomData,
        }
    }
}

impl<V: DiskValue> Iterator for Iter<'_, V> {
    type Item = Result<(FlexId, V), Error>;

    fn next(&mut self) -> Option<Self::Item> {
        let allow = |region: &FlexId| self.targets.as_ref().is_none_or(|t| t.matches(region));
        let leaves = match &mut self.leaves {
            Some(leaves) => leaves,
            slot => match self.tree.read_roots_sync() {
                Ok(roots) => slot.insert(Leaves::new(roots, allow)),
                Err(err) => {
                    // 以降は何も返さないよう、空の状態にしておく
                    *slot = Some(Leaves::new([None, None], allow));
                    return Some(Err(err.into()));
                }
            },
        };
        let file = &self.tree.file;
        let entry = leaves
            .next_sync(allow, |ids| file.read_many_sync(ids))?
            .and_then(|(id, value)| Ok((id, V::decode(value.as_bytes())?)))
            .map_err(Error::from);
        if entry.is_err() {
            leaves.stop();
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
