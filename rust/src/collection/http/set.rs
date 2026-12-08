use super::map::SpatialIdMap;
use super::tree::RemoteTree;
use crate::collection::SpatialIdIter;
use crate::query::{CancellationToken, QueryStream, ReadAsync, Source};
use crate::{AllowedIntervals, Error, FlexId, RangeId, SingleId, SpatialId, ZoomLevel};
use core::iter::FusedIterator;
use reqwest::{Client, IntoUrl};

/// HTTP で読む、disk 形式の空間IDの集合。
#[derive(Debug)]
pub struct SpatialIdSet {
    pub(super) inner: RemoteTree<()>,
}

impl From<SpatialIdMap<()>> for SpatialIdSet {
    /// [`SpatialIdMap<()>`] を [`SpatialIdSet`] へ変換する。
    fn from(map: SpatialIdMap<()>) -> Self {
        Self { inner: map.inner }
    }
}

impl SpatialIdSet {
    /// `url` のファイルを開く。最初のコミットより前のファイルは開けない。
    ///
    /// 読んだページは、最近使ったものから 16 MiB まで持ち、読み直さない。
    ///
    /// 開いたファイルどうしで接続を使い回す、既定の [`Client`] で読む。
    /// タイムアウトやヘッダーを変えるときは [`open_with_client`](Self::open_with_client) を使う。
    pub async fn open(url: impl IntoUrl) -> Result<Self, Error> {
        Self::open_with_client(RemoteTree::<()>::shared_client()?, url).await
    }

    /// [`open`](Self::open) と同じだが、`client` で読む。
    pub async fn open_with_client(client: Client, url: impl IntoUrl) -> Result<Self, Error> {
        Ok(Self {
            inner: RemoteTree::open(client, url).await?,
        })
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

    /// 集合が空かどうかを判定する。
    pub fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }
}

impl Source for SpatialIdSet {
    type Value = ();
    type Mode = ReadAsync;

    fn read_async<'a>(
        &'a self,
        targets: &'a [RangeId],
        token: &'a CancellationToken,
    ) -> QueryStream<'a, ()> {
        self.inner.read_async(targets, token)
    }
}
