use crate::{SpatialIdMap, SpatialIdSet};

impl<V> From<&SpatialIdMap<V>> for SpatialIdSet
where
    V: PartialEq + Clone,
{
    /// 値を捨て、占有空間だけを [`SpatialIdSet`] へ写し取る。元のテーブルは消費しない。
    fn from(table: &SpatialIdMap<V>) -> Self {
        table
            .iter()
            .flex_ids()
            .map(|(flex_id, _)| flex_id)
            .collect()
    }
}

impl<V> From<SpatialIdMap<V>> for SpatialIdSet
where
    V: PartialEq + Clone,
{
    /// [`SpatialIdMap`] を、値を捨てて占有空間だけを持つ [`SpatialIdSet`] へ変換する。
    ///
    /// # 動作例
    ///
    /// 値付きテーブルから集合へ:
    /// ```
    /// use spatial_id::collection::mem::{SpatialIdMap, SpatialIdSet};
    /// use spatial_id::SingleId;
    /// let mut table: SpatialIdMap<u8> = SpatialIdMap::new();
    /// table.insert(SingleId::new(20, 0, 0, 0).unwrap(), 7);
    /// table.insert(SingleId::new(20, 5, 0, 0).unwrap(), 9);
    ///
    /// let set = SpatialIdSet::from(table);
    /// assert!(set.get(SingleId::new(20, 0, 0, 0).unwrap()).next().is_some());
    /// assert!(set.get(SingleId::new(20, 5, 0, 0).unwrap()).next().is_some());
    /// assert!(set.get(SingleId::new(20, 9, 0, 0).unwrap()).next().is_none());
    /// ```
    fn from(table: SpatialIdMap<V>) -> Self {
        Self::from(&table)
    }
}

impl From<SpatialIdSet> for SpatialIdMap<()> {
    /// [`SpatialIdSet`] を値 `()` を持つ [`SpatialIdMap<()>`] へ変換する。
    fn from(set: SpatialIdSet) -> Self {
        Self { inner: set.inner }
    }
}

impl From<&SpatialIdSet> for SpatialIdMap<()> {
    /// [`SpatialIdSet`] を値 `()` を持つ [`SpatialIdMap<()>`] へ写し取る。元の集合は消費しない。
    fn from(set: &SpatialIdSet) -> Self {
        Self {
            inner: set.inner.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SingleId;

    #[test]
    fn set_to_unit_map_owned_and_borrowed() {
        let a = SingleId::new(20, 0, 0, 0).unwrap();
        let b = SingleId::new(20, 5, 0, 0).unwrap();
        let c = SingleId::new(20, 9, 0, 0).unwrap();

        let mut set = SpatialIdSet::new();
        set.insert(a);
        set.insert(b);

        let borrowed = SpatialIdMap::<()>::from(&set);
        assert_eq!(borrowed.count(), set.count());
        assert_eq!(borrowed.get(a).next().map(|(_, v)| *v), Some(()));
        assert_eq!(borrowed.get(b).next().map(|(_, v)| *v), Some(()));
        assert!(borrowed.get(c).next().is_none());

        // 元の集合を変更しても、借用から作ったマップは変わらない
        set.insert(c);
        assert!(borrowed.get(c).next().is_none());

        let owned = SpatialIdMap::<()>::from(set);
        assert_eq!(owned.get(a).next().map(|(_, v)| *v), Some(()));
        assert_eq!(owned.get(b).next().map(|(_, v)| *v), Some(()));
        assert_eq!(owned.get(c).next().map(|(_, v)| *v), Some(()));

        // 往復変換で元の占有空間に戻る
        let roundtrip = SpatialIdSet::from(owned);
        assert!(roundtrip.get(a).next().is_some());
        assert!(roundtrip.get(b).next().is_some());
        assert!(roundtrip.get(c).next().is_some());
    }

    #[test]
    fn empty_set_to_unit_map() {
        let set = SpatialIdSet::new();
        let borrowed = SpatialIdMap::<()>::from(&set);
        assert!(borrowed.is_empty());

        let owned = SpatialIdMap::<()>::from(set);
        assert!(owned.is_empty());
    }
}
