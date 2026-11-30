//! 空間IDの集合 `SpatialIdSet` と、空間IDごとに値を持つマップ `SpatialIdMap`。

#[cfg(feature = "disk")]
pub mod disk;
// 書き込み側は disk だけが使うので、http だけのときは使われない
#[cfg(any(feature = "disk", feature = "http"))]
#[cfg_attr(not(feature = "disk"), allow(dead_code))]
mod format;
#[cfg(feature = "http")]
pub mod http;
mod iter;
#[cfg(feature = "unstable")]
pub(crate) mod json;
pub mod mem;
pub(crate) mod time_reconstruct;

pub use self::iter::{SpatialIdItem, SpatialIdIter};

#[cfg(test)]
#[allow(unused_imports)]
pub(crate) use self::mem::set;
