//! 空間IDの集合 `SpatialIdSet` と、空間IDごとに値を持つマップ `SpatialIdMap`。

#[cfg(feature = "disk")]
pub mod disk;
pub(crate) mod format;
#[cfg(feature = "http")]
pub mod http;
mod iter;
pub(crate) mod json;
pub mod mem;
pub(crate) mod time_reconstruct;

pub use self::format::DiskValue;
pub use self::iter::{SpatialIdItem, SpatialIdIter};

#[cfg(test)]
#[allow(unused_imports)]
pub(crate) use self::mem::set;
