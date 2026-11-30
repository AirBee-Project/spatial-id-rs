//! ファイル上で空間IDを保持・操作するコレクション。

mod cache;
mod core;
mod io;
mod map;
mod set;

pub use self::{core::Iter, io::IoStats};
pub use self::{map::SpatialIdMap, set::SpatialIdSet};
pub use crate::collection::format::DiskValue;
