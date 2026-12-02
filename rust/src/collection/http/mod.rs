//! disk 形式のファイルを HTTP の Range リクエストで読む、読み取り専用のコレクション。
mod map;
mod set;
mod tree;

pub use self::{map::SpatialIdMap, set::SpatialIdSet};
pub use crate::collection::format::DiskValue;
