//! ファイル上で空間IDを保持・操作するコレクション。

mod core;
mod io;
mod map;
mod page;
mod set;
mod value;

pub use self::{core::Iter, io::DiskStats, value::DiskValue};
pub use self::{map::SpatialIdMap, set::SpatialIdSet};
