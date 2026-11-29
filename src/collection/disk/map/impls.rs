use super::SpatialIdMap;
use crate::collection::{IdIter, disk::DiskValue, disk::core::Iter};
use crate::{Error, RangeId};

impl<'a, V: DiskValue> IntoIterator for &'a SpatialIdMap<V> {
    type Item = Result<(RangeId, V), Error>;
    type IntoIter = IdIter<Iter<'a, V>>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
