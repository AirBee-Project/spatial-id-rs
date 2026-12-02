use super::TempFile;
use crate::RangeId;
use crate::collection::{disk::SpatialIdSet as DiskSet, mem::SpatialIdSet as MemSet};

/// iter の flex_ids と single_ids は、メモリ版の同名の切り替えと同じ要素を同じ順に返す。
#[compio::test]
async fn iter_switches_match_mem_set() {
    let file = TempFile::new();
    let ids = [
        RangeId::new(4, [-1, 0], [2, 3], [5, 5]).unwrap(),
        RangeId::new(6, [3, 3], [9, 12], [1, 2]).unwrap(),
    ];
    let mut disk = DiskSet::open(&file.0).await.unwrap();
    let mut mem = MemSet::new();
    for id in ids {
        disk.insert(id).await.unwrap();
        mem.insert(id);
    }

    let flex: Vec<_> = disk.iter().flex_ids().collect::<Result<_, _>>().unwrap();
    assert_eq!(flex, mem.iter().flex_ids().collect::<Vec<_>>());
    let singles: Vec<_> = disk.iter().single_ids().collect::<Result<_, _>>().unwrap();
    assert_eq!(singles, mem.iter().single_ids().collect::<Vec<_>>());
    disk.close().await.unwrap();
}
