use super::TempFile;
use crate::RangeId;
use crate::collection::{disk::SpatialIdMap as DiskMap, mem::SpatialIdMap as MemMap};

/// iter の flex_ids と single_ids は、メモリ版の同名の切り替えと同じ要素を同じ順に返す。
#[compio::test]
async fn iter_switches_match_mem_map() {
    let file = TempFile::new();
    let ids = [
        RangeId::new(4, [-1, 0], [2, 3], [5, 5]).unwrap(),
        RangeId::new(6, [3, 3], [9, 12], [1, 2]).unwrap(),
    ];
    let mut disk = DiskMap::<u32>::open(&file.0).await.unwrap();
    let mut mem = MemMap::<u32>::new();
    for (value, id) in ids.into_iter().enumerate() {
        disk.insert(id, value as u32).await.unwrap();
        mem.insert(id, value as u32);
    }

    let flex: Vec<_> = disk.iter().flex_ids().collect::<Result<_, _>>().unwrap();
    let mem_flex: Vec<_> = mem.iter().flex_ids().map(|(id, &v)| (id, v)).collect();
    assert_eq!(flex, mem_flex);

    let singles: Vec<_> = disk.iter().single_ids().collect::<Result<_, _>>().unwrap();
    let mem_singles: Vec<_> = mem.iter().single_ids().map(|(id, &v)| (id, v)).collect();
    assert_eq!(singles, mem_singles);
    disk.close().await.unwrap();
}
