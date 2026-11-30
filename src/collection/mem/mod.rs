//! メモリ上で空間IDを保持・操作するコレクション。

pub(crate) mod core;
mod map;
#[cfg(test)]
pub(crate) mod set;
#[cfg(not(test))]
mod set;
mod traits;

pub use self::core::IntoIter;
pub use map::SpatialIdMap;
pub use set::SpatialIdSet;
