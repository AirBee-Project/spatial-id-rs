use super::TempFile;
use crate::collection::disk::{SpatialIdMap as DiskMap, SpatialIdSet as DiskSet};
use crate::{Error, SingleId, StorageError};

/// 開いているファイルはほかのハンドルから開けず、閉じたあとも Map のファイルは Set として開けない。
#[compio::test]
async fn rejects_locked_file_and_map_file() {
    let map_file = TempFile::new();
    let mut map = DiskMap::<u8>::open(&map_file.0).await.unwrap();
    map.insert(SingleId::new(20, 0, 0, 0).unwrap(), 7)
        .await
        .unwrap();
    map.commit().await.unwrap();
    assert!(matches!(
        DiskSet::open(&map_file.0).await,
        Err(Error::Storage(StorageError::Locked))
    ));
    map.close().await.unwrap();

    assert!(matches!(
        DiskSet::open(&map_file.0).await,
        Err(Error::Storage(StorageError::Incompatible))
    ));
}
