use crate::collection::disk::{IoStats, core::FlexTreeCore, core::Iter};
use crate::collection::format::{DiskValue, EncodedValue};
use crate::collection::{SpatialIdIter, mem};
use crate::{AllowedIntervals, Error, FlexId, RangeId, SingleId, SpatialId, ZoomLevel};
use alloc::vec;
use core::iter::FusedIterator;
use std::path::Path;

mod impls;
#[cfg(test)]
mod test;

#[derive(Debug)]
pub struct SpatialIdMap<V> {
    inner: FlexTreeCore<V>,
}

impl<V: DiskValue> SpatialIdMap<V> {
    /// [`DiskValue::encode`] が返せるバイト列の最大長。超える値を書き込むと [`StorageError::ValueTooLarge`](crate::StorageError::ValueTooLarge) になる。
    pub const MAX_VALUE_LEN: usize = EncodedValue::MAX_LEN;

    /// ファイルを開く。存在しなければ空のファイルを作る。
    pub async fn open(path: impl AsRef<Path>) -> Result<Self, Error> {
        Ok(Self {
            inner: FlexTreeCore::open(path).await?,
        })
    }

    /// 空間に値を挿入する。既に値がある場所は上書きされる。
    pub async fn insert<T: SpatialId>(&mut self, target: T, value: V) -> Result<(), Error> {
        self.inner.insert(target.flex_ids(), value).await
    }

    /// まだ値のない場所にだけ挿入する（Upsert）。既に値がある場所はそのまま保つ。
    pub async fn upsert<T: SpatialId>(&mut self, target: T, value: V) -> Result<(), Error> {
        self.inner.upsert(target.flex_ids(), value).await
    }

    /// 指定した空間（target）をツリーからくり抜き、削除された領域とその値を返す。
    ///
    /// 返す領域は [`get`](Self::get) と同じく `target` を構成する [`FlexId`] ごとに切り取った断片で、
    /// 隣り合う同じ値の断片も結合しない。F が 0 以上の側、負の側の順に並び、それぞれの中は `target` の順になる。
    pub async fn remove<T: SpatialId>(
        &mut self,
        target: T,
    ) -> Result<SpatialIdIter<vec::IntoIter<(FlexId, V)>>, Error> {
        let removed = self.inner.remove(target.flex_ids()).await?;
        Ok(SpatialIdIter::new(removed.into_iter()))
    }

    /// 指定した空間と重なる領域を、指定した空間との共通部分に切り取って値とともに返す。
    pub async fn get<T: SpatialId>(
        &self,
        target: T,
    ) -> Result<SpatialIdIter<vec::IntoIter<(FlexId, V)>>, Error> {
        let found = self.inner.get(target.flex_ids()).await?;
        Ok(SpatialIdIter::new(found.into_iter()))
    }

    /// [`get`](Self::get) と異なり切り取りを行わず、`target` と重なった空間IDと値をそのまま返す。
    pub async fn get_overlapping<T: SpatialId>(
        &self,
        target: T,
    ) -> Result<SpatialIdIter<vec::IntoIter<(FlexId, V)>>, Error> {
        let found = self.inner.get_overlapping([target]).await?;
        Ok(SpatialIdIter::new(found.into_iter()))
    }

    pub async fn reconstructed_time_ranges(
        &self,
        allowed_intervals: Option<&AllowedIntervals>,
    ) -> Result<impl ExactSizeIterator<Item = (RangeId, V)> + FusedIterator + use<V>, Error> {
        let ranges = self
            .inner
            .reconstructed_time_ranges(allowed_intervals)
            .await?;
        Ok(ranges.into_iter())
    }

    /// [`reconstructed_time_ranges`](Self::reconstructed_time_ranges) を、マップ全体の最大ズームレベルに揃えた [`SingleId`] へ展開する。
    pub async fn flat_single_ids(
        &self,
        allowed_intervals: Option<&AllowedIntervals>,
    ) -> Result<impl Iterator<Item = (SingleId, V)> + use<V>, Error> {
        self.inner.flat_single_ids(allowed_intervals).await
    }

    /// ここまでの変更をファイルに残す。
    pub async fn commit(&mut self) -> Result<(), Error> {
        self.inner.commit().await
    }

    /// 最後のコミット以降の変更を捨て、直前のコミットの状態に戻す。
    pub fn abort(&mut self) {
        self.inner.abort();
    }

    /// ここまでの変更をコミットし、ファイルを生きているページだけに詰め直す。
    pub async fn compact(&mut self) -> Result<(), Error> {
        self.inner.compact().await
    }

    /// ファイルを閉じる。コミットしていない変更は捨てる。
    pub async fn close(self) -> Result<(), Error> {
        self.inner.close().await
    }

    /// マップに保持されているすべての空間と値のペアを、ページ単位で同期的に読み出しながら返す。
    pub fn iter(&self) -> SpatialIdIter<Iter<'_, V>> {
        SpatialIdIter::new(self.inner.iter())
    }

    /// 保持している [`FlexId`] の総数を返す。
    pub async fn count(&self) -> Result<usize, Error> {
        self.inner.count().await
    }

    /// 保持しているすべての [`FlexId`] のうち、最大のズームレベル値を返す。空なら [`None`]。
    pub async fn max_zoomlevel(&self) -> Result<Option<ZoomLevel>, Error> {
        self.inner.max_zoomlevel().await
    }

    /// マップが空かどうかを判定する。
    pub fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }

    /// 開いてからの I/O の累計を返す。
    pub fn stats(&self) -> IoStats {
        self.inner.stats()
    }

    /// ファイルの大きさ（バイト）を返す。どこからも参照されなくなったページも、[`compact`](Self::compact) するまでは含む。
    pub fn file_size(&self) -> u64 {
        self.inner.file_size()
    }

    /// マップのすべての値を削除する。永続化するには [`commit`](Self::commit) を呼ぶ。
    pub fn clear(&mut self) {
        self.inner.clear();
    }

    /// マップのすべての値を `map` の値に置き換える。永続化するには [`commit`](Self::commit) を呼ぶ。
    ///
    /// 木をメモリ上で組んでからまとめてページに分けるので、同じ値を1件ずつ [`insert`](Self::insert) するより速い。
    pub async fn copy_from(&mut self, map: &mem::SpatialIdMap<V>) -> Result<(), Error> {
        self.inner.replace(map.inner.to_disk_roots()?).await
    }
}

impl<V: DiskValue + Ord> SpatialIdMap<V> {
    /// マップ全体に存在する値の範囲 `(最小, 最大)`。空なら [`None`]。
    pub async fn value_range(&self) -> Result<Option<(V, V)>, Error> {
        self.inner.value_range().await
    }
}
