use super::SpatialIdMap;
use crate::collection::disk::SpatialIdSet;
use crate::collection::{SpatialIdIter, disk::core::Iter, format::DiskValue};
use crate::query::{
    CancellationToken, QueryIter, QueryStream, ReadSync, SafeValue, Source, SyncSource,
};
use crate::{Error, RangeId};

impl From<SpatialIdSet> for SpatialIdMap<()> {
    /// [`SpatialIdSet`] を [`SpatialIdMap<()>`] へ変換する。
    fn from(set: SpatialIdSet) -> Self {
        Self { inner: set.inner }
    }
}

impl<'a, V: DiskValue> IntoIterator for &'a SpatialIdMap<V> {
    type Item = Result<(RangeId, V), Error>;
    type IntoIter = SpatialIdIter<Iter<'a, V>>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<V: DiskValue + SafeValue + 'static> Source for SpatialIdMap<V> {
    type Value = V;
    type Mode = ReadSync;

    fn read_async<'a>(
        &'a self,
        targets: &'a [RangeId],
        token: &'a CancellationToken,
    ) -> QueryStream<'a, V> {
        self.inner.read_async(targets, token)
    }

    fn location(&self) -> Option<crate::query::plan::Location> {
        self.inner.location()
    }
}

impl<V: DiskValue + SafeValue + 'static> SyncSource for SpatialIdMap<V> {
    fn read<'a>(
        &'a self,
        targets: &[RangeId],
        token: &CancellationToken,
    ) -> Result<QueryIter<'a, V>, Error> {
        self.inner.read(targets, token)
    }
}
