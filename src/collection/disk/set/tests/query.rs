use super::TempFile;
use crate::collection::{disk::SpatialIdSet as DiskSet, mem::SpatialIdSet as MemSet};
use crate::{RangeId, SingleId};

#[compio::test]
async fn basic_operations_match_mem_set() {
    let file = TempFile::new();
    let s1 = SingleId::new(20, 0, 10, 20).unwrap();
    let s2 = SingleId::new(20, 0, 11, 20).unwrap();
    let r = RangeId::new(20, [0, 1], [10, 11], [20, 20]).unwrap();

    let mut disk = DiskSet::open(&file.0).await.unwrap();
    let mut mem = MemSet::new();
    assert!(disk.is_empty());

    disk.insert(s1).await.unwrap();
    mem.insert(s1);
    disk.insert(r).await.unwrap();
    mem.insert(r);
    assert_eq!(
        disk.remove(s2).await.unwrap().collect::<Vec<_>>(),
        mem.remove(s2).collect::<Vec<_>>()
    );
    disk.commit().await.unwrap();

    assert_eq!(disk.is_empty(), mem.is_empty());
    assert_eq!(disk.count().await.unwrap(), mem.count());
    assert_eq!(disk.max_zoomlevel().await.unwrap(), mem.max_zoomlevel());
    assert_eq!(
        disk.get(r).await.unwrap().collect::<Vec<_>>(),
        mem.get(r).collect::<Vec<_>>()
    );
    assert_eq!(
        disk.get_overlapping(s1).await.unwrap().collect::<Vec<_>>(),
        mem.get_overlapping(s1).collect::<Vec<_>>()
    );
    assert_eq!(
        disk.flat_single_ids(None)
            .await
            .unwrap()
            .collect::<Vec<_>>(),
        mem.flat_single_ids(None).collect::<Vec<_>>()
    );

    let expected: Vec<RangeId> = mem.iter().collect();
    assert_eq!(
        disk.iter().map(Result::unwrap).collect::<Vec<_>>(),
        expected
    );
    assert_eq!(
        (&disk).into_iter().map(Result::unwrap).collect::<Vec<_>>(),
        expected
    );
    disk.close().await.unwrap();

    let reopened = DiskSet::open(&file.0).await.unwrap();
    assert_eq!(
        reopened.iter().collect::<Result<Vec<_>, _>>().unwrap(),
        expected
    );
    reopened.close().await.unwrap();
}
