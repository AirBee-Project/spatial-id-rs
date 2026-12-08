use super::SpatialIdSet;
use crate::collection::disk::SpatialIdMap;
use crate::collection::{SpatialIdIter, disk::core::Iter};
use crate::{Error, FlexId, RangeId};
use core::iter::Map;

impl From<SpatialIdMap<()>> for SpatialIdSet {
    /// [`SpatialIdMap<()>`] を [`SpatialIdSet`] へ変換する。
    fn from(map: SpatialIdMap<()>) -> Self {
        Self { inner: map.inner }
    }
}

impl<'a> IntoIterator for &'a SpatialIdSet {
    type Item = Result<RangeId, Error>;
    type IntoIter =
        SpatialIdIter<Map<Iter<'a, ()>, fn(Result<(FlexId, ()), Error>) -> Result<FlexId, Error>>>;

    fn into_iter(self) -> Self::IntoIter {
        SpatialIdIter::new(self.inner.iter().map(|entry| entry.map(|(id, ())| id)))
    }
}
