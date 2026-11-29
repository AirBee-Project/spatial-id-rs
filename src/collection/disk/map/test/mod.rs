mod flex;
mod insert;
mod persist;
mod query;

use crate::RangeId;
use crate::collection::disk::{DiskValue, SpatialIdMap as DiskMap};
use crate::collection::mem::SpatialIdMap as MemMap;

/// ディスク版の全件を、メモリ版の `iter` と比べられる形で読み出す。
fn entries<V: DiskValue>(disk: &DiskMap<V>) -> Vec<(RangeId, V)> {
    disk.iter().collect::<Result<_, _>>().unwrap()
}

fn mem_entries<V: Clone + PartialEq>(mem: &MemMap<V>) -> Vec<(RangeId, V)> {
    mem.iter().map(|(id, v)| (id, v.clone())).collect()
}

struct TempFile(std::path::PathBuf);

impl TempFile {
    fn new() -> Self {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "spatial-id-disk-map-{}-{}",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_file(&path);
        TempFile(path)
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}
