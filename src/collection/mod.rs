//! 空間IDの集合 `SpatialIdSet` と、空間IDごとに値を持つマップ `SpatialIdMap`。

#[cfg(feature = "disk")]
pub mod disk;
#[cfg(feature = "disk")]
mod format;
mod iter;
#[cfg(feature = "unstable")]
pub(crate) mod json;
pub mod mem;
pub(crate) mod time_reconstruct;

pub use self::iter::{FlexEntry, IdIter};

#[cfg(test)]
#[allow(unused_imports)]
pub(crate) use self::mem::set;
