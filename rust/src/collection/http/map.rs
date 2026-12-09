use super::set::SpatialIdSet;
use super::tree::RemoteTree;
use crate::collection::{SpatialIdIter, format::DiskValue};
use crate::query::{CancellationToken, QueryStream, ReadAsync, SafeValue, Source};
use crate::{AllowedIntervals, Error, FlexId, RangeId, SingleId, SpatialId, ZoomLevel};
use alloc::vec;
use core::iter::FusedIterator;
use reqwest::{Client, IntoUrl};

/// HTTP で読む、disk 形式の空間IDごとに値を持つマップ。
#[derive(Debug)]
pub struct SpatialIdMap<V> {
    pub(super) inner: RemoteTree<V>,
}

impl From<SpatialIdSet> for SpatialIdMap<()> {
    /// [`SpatialIdSet`] を [`SpatialIdMap<()>`] へ変換する。
    fn from(set: SpatialIdSet) -> Self {
        Self { inner: set.inner }
    }
}

impl<V: DiskValue> SpatialIdMap<V> {
    /// `url` のファイルを開く。最初のコミットより前のファイルは開けない。
    ///
    /// 読んだページは、最近使ったものから 16 MiB まで持ち、読み直さない。
    ///
    /// 開いたファイルどうしで接続を使い回す、既定の [`Client`] で読む。
    /// タイムアウトやヘッダーを変えるときは [`open_with_client`](Self::open_with_client) を使う。
    pub async fn open(url: impl IntoUrl) -> Result<Self, Error> {
        Self::open_with_client(RemoteTree::<V>::shared_client()?, url).await
    }

    /// [`open`](Self::open) と同じだが、`client` で読む。
    pub async fn open_with_client(client: Client, url: impl IntoUrl) -> Result<Self, Error> {
        Ok(Self {
            inner: RemoteTree::open(client, url).await?,
        })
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
}

impl<V: DiskValue + Ord> SpatialIdMap<V> {
    /// マップ全体に存在する値の範囲 `(最小, 最大)`。空なら [`None`]。
    pub async fn value_range(&self) -> Result<Option<(V, V)>, Error> {
        self.inner.value_range().await
    }
}

impl<V: DiskValue + SafeValue + 'static> Source for SpatialIdMap<V> {
    type Value = V;
    type Mode = ReadAsync;

    fn read_async<'a>(
        &'a self,
        targets: &'a [RangeId],
        token: &'a CancellationToken,
    ) -> QueryStream<'a, V> {
        self.inner.read_async(targets, token)
    }

    fn location(&self) -> Option<crate::query::plan::Location> {
        self.inner.location()
    }
}
