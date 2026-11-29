use super::{TempFile, entries, mem_entries};
use crate::collection::{disk::SpatialIdMap as DiskMap, mem::SpatialIdMap as MemMap};
use crate::{FlexId, RangeId, SingleId};

#[compio::test]
async fn basic_operations_match_mem_map() {
    let file = TempFile::new();
    let s1 = SingleId::new(20, 0, 10, 20).unwrap();
    let s2 = SingleId::new(20, 0, 11, 20).unwrap();
    let r = RangeId::new(20, [0, 1], [10, 11], [20, 20]).unwrap();
    let f = FlexId::new(19, 0, 19, 5, 20, 20).unwrap();

    let mut disk = DiskMap::<i32>::open(&file.0).await.unwrap();
    let mut mem = MemMap::<i32>::new();
    assert!(disk.is_empty());
    assert_eq!(disk.value_range().await.unwrap(), None);

    disk.insert(s1, 10).await.unwrap();
    mem.insert(s1, 10);
    disk.upsert(r, 20).await.unwrap();
    mem.upsert(r, 20);
    disk.insert(s2, 30).await.unwrap();
    mem.insert(s2, 30);

    assert_eq!(disk.is_empty(), mem.is_empty());
    assert_eq!(disk.count().await.unwrap(), mem.count());
    assert_eq!(disk.max_zoomlevel().await.unwrap(), mem.max_zoomlevel());
    assert_eq!(
        disk.value_range().await.unwrap(),
        mem.value_range().map(|(&lo, &hi)| (lo, hi))
    );

    let expected_get: Vec<(RangeId, i32)> = mem.get(f).map(|(id, &v)| (id, v)).collect();
    assert_eq!(disk.get(f).await.unwrap().collect::<Vec<_>>(), expected_get);
    let expected_overlap: Vec<(RangeId, i32)> =
        mem.get_overlapping(s1).map(|(id, &v)| (id, v)).collect();
    assert_eq!(
        disk.get_overlapping(s1).await.unwrap().collect::<Vec<_>>(),
        expected_overlap
    );

    let expected_all: Vec<(RangeId, i32)> = mem.iter().map(|(id, &v)| (id, v)).collect();
    assert_eq!(
        disk.iter().map(Result::unwrap).collect::<Vec<_>>(),
        expected_all
    );
    assert_eq!(
        (&disk).into_iter().map(Result::unwrap).collect::<Vec<_>>(),
        expected_all
    );

    assert_eq!(
        disk.remove(s1).await.unwrap().collect::<Vec<_>>(),
        mem.remove(s1).collect::<Vec<_>>()
    );
    disk.commit().await.unwrap();
    let expected_after: Vec<(RangeId, i32)> = mem.iter().map(|(id, &v)| (id, v)).collect();
    assert_eq!(entries(&disk), expected_after);
    disk.close().await.unwrap();

    let mut reopened = DiskMap::<i32>::open(&file.0).await.unwrap();
    assert_eq!(entries(&reopened), expected_after);
    reopened.compact().await.unwrap();
    reopened.clear();
    assert!(reopened.is_empty());
    reopened.close().await.unwrap();
}

/// F の正負をまたぐ target でも、get と remove はメモリ版と同じ領域を同じ順に返す。
/// remove は、メモリ版と同じ領域と値を、結合しない断片のまま返す。
#[compio::test]
async fn get_and_remove_across_roots_match_mem_map() {
    let file = TempFile::new();
    let target = RangeId::new(3, [-2, 1], [0, 1], [0, 0]).unwrap();
    let wide = SingleId::new(1, 0, 1, 1).unwrap();
    let cut = RangeId::new(3, [0, 1], [2, 3], [2, 3]).unwrap();

    let mut disk = DiskMap::<u32>::open(&file.0).await.unwrap();
    let mut mem = MemMap::<u32>::new();
    for (value, id) in target.single_ids().enumerate() {
        disk.insert(id, value as u32).await.unwrap();
        mem.insert(id, value as u32);
    }
    disk.insert(wide, 99).await.unwrap();
    mem.insert(wide, 99);

    let expected: Vec<(RangeId, u32)> = mem.get(target).map(|(id, &v)| (id, v)).collect();
    assert_eq!(
        disk.get(target).await.unwrap().collect::<Vec<_>>(),
        expected
    );

    for target in [cut, target] {
        let expected: Vec<(RangeId, u32)> = mem.remove(target).collect();
        let removed: MemMap<u32> = disk.remove(target).await.unwrap().collect();
        assert_eq!(mem_entries(&removed), expected);
    }
    assert_eq!(entries(&disk), mem_entries(&mem));
    disk.close().await.unwrap();
}
