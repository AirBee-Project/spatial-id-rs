use super::SpatialIdSet;
use crate::collection::{IdIter, disk::core::Iter};
use crate::query::{CancellationToken, QueryIter, Source};
use crate::{Error, FlexId, RangeId};
use core::iter::Map;

impl<'a> IntoIterator for &'a SpatialIdSet {
    type Item = Result<RangeId, Error>;
    type IntoIter =
        IdIter<Map<Iter<'a, ()>, fn(Result<(FlexId, ()), Error>) -> Result<FlexId, Error>>>;

    fn into_iter(self) -> Self::IntoIter {
        IdIter::new(self.inner.iter().map(|entry| entry.map(|(id, ())| id)))
    }
}

impl Source for SpatialIdSet {
    type Value = ();

    fn read_flex_ids<'a>(
        &'a self,
        targets: &[RangeId],
        _token: &CancellationToken,
    ) -> Result<QueryIter<'a, ()>, Error> {
        Ok(QueryIter::new(self.inner.get_overlapping_sync(targets)))
    }
}
