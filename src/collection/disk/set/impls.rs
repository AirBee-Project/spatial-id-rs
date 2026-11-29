use super::SpatialIdSet;
use crate::collection::{IdIter, disk::core::Iter};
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
