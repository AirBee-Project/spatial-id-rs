use crate::collection::{SpatialIdIter, disk::IoStats, disk::core::FlexTreeCore, mem};
use crate::{AllowedIntervals, Error, FlexId, RangeId, SingleId, SpatialId, ZoomLevel};
use core::iter::FusedIterator;
use std::path::Path;

mod impls;
#[cfg(test)]
mod tests;

#[derive(Debug)]
pub struct SpatialIdSet {
    inner: FlexTreeCore<()>,
}

impl SpatialIdSet {
    /// ファイルを開く。存在しなければ空のファイルを作る。
    pub async fn open(path: impl AsRef<Path>) -> Result<Self, Error> {
        Ok(Self {
            inner: FlexTreeCore::open(path).await?,
        })
    }

    /// 集合に対して空間IDを挿入する。
    pub async fn insert<S: SpatialId>(&mut self, target: S) -> Result<(), Error> {
        self.inner.insert(target.flex_ids(), ()).await
    }

    /// 集合から指定した空間IDと重なる空間IDを切り出して削除する。削除した部分の空間IDを返す。
    ///
    /// 返す空間IDは [`get`](Self::get) と同じく `target` を構成する [`FlexId`] ごとに切り取った断片で、
    /// 隣り合う断片も結合しない。F が 0 以上の側、負の側の順に並び、それぞれの中は `target` の順になる。
    pub async fn remove<S: SpatialId>(
        &mut self,
        target: S,
    ) -> Result<SpatialIdIter<impl ExactSizeIterator<Item = FlexId> + FusedIterator + use<S>>, Error>
    {
        let removed = self.inner.remove(target.flex_ids()).await?;
        Ok(SpatialIdIter::new(removed.into_iter().map(|(id, ())| id)))
    }

    /// 集合から指定した空間IDと重なる空間IDを切り出して返す。
    pub async fn get<S: SpatialId>(
        &self,
        target: S,
    ) -> Result<SpatialIdIter<impl ExactSizeIterator<Item = FlexId> + FusedIterator + use<S>>, Error>
    {
        let found = self.inner.get(target.flex_ids()).await?;
        Ok(SpatialIdIter::new(found.into_iter().map(|(id, ())| id)))
    }

    /// 指定した空間IDと接触していたすべての空間IDを返す。
    /// [`get`](Self::get) と異なり切り取りを行わず、`target` と重なった空間IDをそのまま返す。
    pub async fn get_overlapping<S: SpatialId>(
        &self,
        target: S,
    ) -> Result<SpatialIdIter<impl ExactSizeIterator<Item = FlexId> + FusedIterator + use<S>>, Error>
    {
        let found = self.inner.get_overlapping([target]).await?;
        Ok(SpatialIdIter::new(found.into_iter().map(|(id, ())| id)))
    }

    /// 集合の内部にある [`FlexId`] の個数を返す。
    pub async fn count(&self) -> Result<usize, Error> {
        self.inner.count().await
    }

    /// 集合の内部にあるすべての [`FlexId`] のうち、最大のズームレベル値を返す。空なら [`None`]。
    pub async fn max_zoomlevel(&self) -> Result<Option<ZoomLevel>, Error> {
        self.inner.max_zoomlevel().await
    }

    pub async fn reconstructed_time_ranges(
        &self,
        allowed_intervals: Option<&AllowedIntervals>,
    ) -> Result<impl ExactSizeIterator<Item = RangeId> + FusedIterator + use<>, Error> {
        let ranges = self
            .inner
            .reconstructed_time_ranges(allowed_intervals)
            .await?;
        Ok(ranges.into_iter().map(|(range, ())| range))
    }

    /// [`reconstructed_time_ranges`](Self::reconstructed_time_ranges) を、集合全体の最大ズームレベルに揃えた [`SingleId`] へ展開する。
    pub async fn flat_single_ids(
        &self,
        allowed_intervals: Option<&AllowedIntervals>,
    ) -> Result<impl Iterator<Item = SingleId> + use<>, Error> {
        let singles = self.inner.flat_single_ids(allowed_intervals).await?;
        Ok(singles.map(|(id, ())| id))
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

    /// 集合の内部の空間IDをすべて削除する。永続化するには [`commit`](Self::commit) を呼ぶ。
    pub fn clear(&mut self) {
        self.inner.clear();
    }

    /// 集合の空間IDをすべて `set` の空間IDに置き換える。永続化するには [`commit`](Self::commit) を呼ぶ。
    ///
    /// 木をメモリ上で組んでからまとめてページに分けるので、同じ空間IDを1件ずつ [`insert`](Self::insert) するより速い。
    pub async fn copy_from(&mut self, set: &mem::SpatialIdSet) -> Result<(), Error> {
        self.inner.replace(set.inner.to_disk_roots()?).await
    }

    /// 集合が空かどうかを判定する。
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

    /// 集合が保持するすべての空間IDを、ページ単位で同期的に読み出しながら返す。
    pub fn iter(&self) -> <&Self as IntoIterator>::IntoIter {
        self.into_iter()
    }
}
