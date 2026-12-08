use super::SpatialIdSet;
use crate::collection::disk::SpatialIdMap;
use crate::collection::{SpatialIdIter, disk::core::Iter};
use crate::query::{CancellationToken, QueryIter, QueryStream, ReadSync, Source, SyncSource};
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

impl Source for SpatialIdSet {
    type Value = ();
    type Mode = ReadSync;

    fn read_async<'a>(
        &'a self,
        targets: &'a [RangeId],
        token: &'a CancellationToken,
    ) -> QueryStream<'a, ()> {
        self.inner.read_async(targets, token)
    }
}

impl SyncSource for SpatialIdSet {
    fn read<'a>(
        &'a self,
        targets: &[RangeId],
        token: &CancellationToken,
    ) -> Result<QueryIter<'a, ()>, Error> {
        self.inner.read(targets, token)
    }
}
