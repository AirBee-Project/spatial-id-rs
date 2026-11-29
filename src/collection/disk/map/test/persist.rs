use super::{TempFile, entries, mem_entries};
use crate::collection::{disk::SpatialIdMap as DiskMap, mem::SpatialIdMap as MemMap};
use crate::{Error, SingleId, StorageError};

/// abort は最後のコミット以降の変更を捨て、そのあとの変更とコミットは続けられる。
#[compio::test]
async fn abort_discards_changes_after_last_commit() {
    let file = TempFile::new();
    let a = SingleId::new(10, 0, 1, 2).unwrap();
    let b = SingleId::new(10, -1, 3, 4).unwrap();
    let mut disk = DiskMap::<u32>::open(&file.0).await.unwrap();
    let mut committed = MemMap::<u32>::new();
    disk.insert(a, 1).await.unwrap();
    disk.abort();
    assert!(disk.is_empty());

    disk.insert(a, 1).await.unwrap();
    committed.insert(a, 1);
    disk.commit().await.unwrap();

    disk.insert(a, 2).await.unwrap();
    disk.insert(b, 3).await.unwrap();
    disk.clear();
    disk.abort();
    assert_eq!(entries(&disk), mem_entries(&committed));

    disk.insert(b, 3).await.unwrap();
    committed.insert(b, 3);
    disk.commit().await.unwrap();
    disk.close().await.unwrap();

    let reopened = DiskMap::<u32>::open(&file.0).await.unwrap();
    assert_eq!(entries(&reopened), mem_entries(&committed));
    reopened.close().await.unwrap();
}

/// 別の値の型で作ったファイルは Incompatible で開けない。
#[compio::test]
async fn rejects_file_of_other_value_type() {
    let file = TempFile::new();
    let mut disk = DiskMap::<String>::open(&file.0).await.unwrap();
    disk.insert(SingleId::new(12, 0, 10, 20).unwrap(), "alpha".into())
        .await
        .unwrap();
    disk.commit().await.unwrap();
    disk.close().await.unwrap();

    assert!(matches!(
        DiskMap::<u64>::open(&file.0).await,
        Err(Error::Storage(StorageError::Incompatible))
    ));
}
