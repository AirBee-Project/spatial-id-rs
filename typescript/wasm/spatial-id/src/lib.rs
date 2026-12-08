//! spatial-id-rs の `SpatialIdSet` と `SpatialIdMap` を JS から使えるようにする。
//!
//! 空間 ID は数値列でやりとりする。形式は [`codec`] にある。

mod codec;
mod geometry;
mod http;
mod map;
mod query;
mod set;
mod value;

#[cfg(all(feature = "parallel", target_arch = "wasm32"))]
#[global_allocator]
static ALLOCATOR: talc::wasm_sharded::ShardedTalc = talc::wasm_sharded::ShardedTalc::new();

pub use geometry::*;
pub use http::{HttpSpatialIdMap, HttpSpatialIdSet};
pub use map::SpatialIdMap;
pub use query::Query;
pub use set::SpatialIdSet;

/// `panic = "abort"` では panic が位置もメッセージもない `unreachable` になるので、abort の前に Console へ出す
#[wasm_bindgen::prelude::wasm_bindgen(start)]
fn start() {
    console_error_panic_hook::set_once();
}
#[cfg(feature = "parallel")]
pub use wasm_bindgen_rayon::init_thread_pool;
