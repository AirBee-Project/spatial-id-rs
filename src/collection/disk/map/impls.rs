use super::SpatialIdMap;
use crate::collection::{IdIter, disk::DiskValue, disk::core::Iter};
use crate::query::{CancellationToken, QueryIter, SafeValue, Source};
use crate::{Error, RangeId};

impl<'a, V: DiskValue> IntoIterator for &'a SpatialIdMap<V> {
    type Item = Result<(RangeId, V), Error>;
    type IntoIter = IdIter<Iter<'a, V>>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<V: DiskValue + SafeValue + 'static> Source for SpatialIdMap<V> {
    type Value = V;

    fn read_flex_ids<'a>(
        &'a self,
        targets: &[RangeId],
        _token: &CancellationToken,
    ) -> Result<QueryIter<'a, V>, Error> {
        Ok(QueryIter::new(self.inner.get_overlapping_sync(targets)))
    }
}
