use super::{TempFile, entries};
use crate::collection::disk::SpatialIdMap as DiskMap;
use crate::{Error, RangeId, SingleId, StorageError};

/// 長すぎる値の insert は ValueTooLarge を返し、中身を変えない。
#[compio::test]
async fn insert_rejects_too_large_value() {
    let file = TempFile::new();
    let id = SingleId::new(10, 0, 1, 2).unwrap();
    let max_len = DiskMap::<String>::MAX_VALUE_LEN;
    let mut disk = DiskMap::<String>::open(&file.0).await.unwrap();
    disk.insert(id, "x".repeat(max_len)).await.unwrap();
    assert_eq!(
        disk.insert(id, "y".repeat(max_len + 1)).await.unwrap_err(),
        Error::Storage(StorageError::ValueTooLarge)
    );
    assert_eq!(entries(&disk), [(RangeId::from(id), "x".repeat(max_len))]);
    disk.close().await.unwrap();
}
