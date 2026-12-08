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

#[compio::test]
async fn set_and_unit_map_roundtrip() {
    let file = TempFile::new();
    let a = SingleId::new(20, 0, 0, 0).unwrap();
    let b = SingleId::new(20, 5, 0, 0).unwrap();

    let mut set = DiskSet::open(&file.0).await.unwrap();
    set.insert(a).await.unwrap();

    let mut map = DiskMap::<()>::from(set);
    assert_eq!(map.get(a).await.unwrap().next().map(|(_, v)| v), Some(()));
    map.insert(b, ()).await.unwrap();
    map.commit().await.unwrap();

    let set = DiskSet::from(map);
    assert!(set.get(a).await.unwrap().next().is_some());
    assert!(set.get(b).await.unwrap().next().is_some());
    assert_eq!(set.count().await.unwrap(), 2);
    set.close().await.unwrap();
}
