use crate::collection::format::{
    DiskValue, EncodedValue, Leaves, MetaPage, Page, PageCache, PageId,
};
use crate::collection::time_reconstruct;
use crate::id::{dimension::Dimension, flex_id::ops::OverlapTargets};
use crate::query::{CancellationToken, QueryStream, ReadAsync, SafeValue, Source};
use crate::{AllowedIntervals, Error, FlexId, RangeId, SingleId, StorageError, ZoomLevel};
use alloc::{boxed::Box, vec::Vec};
use core::{fmt, iter, marker::PhantomData, ops::Range};
use futures_util::future::try_join_all;
use reqwest::header::{ETAG, HeaderValue, IF_MATCH, RANGE};
use reqwest::{Client, IntoUrl, StatusCode, Url};
use std::{collections::HashMap, sync::Mutex, sync::OnceLock, sync::PoisonError};

/// disk 形式のファイルを HTTP の Range リクエストで読む木。
pub(super) struct RemoteTree<V> {
    client: Client,
    url: Url,
    /// 開いたときのファイルの `ETag`。読むたびに `If-Match` で送り、置き換えに気づけるようにする。
    etag: Option<HeaderValue>,
    roots: [Option<PageId>; 2],
    /// 読んだページ。中身は [`etag`](Self::etag) の版に固定されるので、無効化せずに使い回す。
    cache: Mutex<PageCache>,
    value: PhantomData<fn() -> V>,
}

impl<V: DiskValue> RemoteTree<V> {
    /// 1 つの Range にまとめて読む、ページの間の隙間の上限。
    /// 往復が 1 回増える待ち時間は、数ページを余分に受け取る時間より長くなりやすい。
    const MAX_GAP_PAGES: u64 = 4;

    /// [`open`](super::SpatialIdMap::open) が使う [`Client`]。接続を使い回せるよう、全体で 1 つにする。
    pub(super) fn shared_client() -> Result<Client, StorageError> {
        static CLIENT: OnceLock<Result<Client, StorageError>> = OnceLock::new();
        CLIENT
            .get_or_init(|| Client::builder().build().map_err(StorageError::from))
            .clone()
    }

    pub(super) async fn open(client: Client, url: impl IntoUrl) -> Result<Self, Error> {
        let url = url.into_url().map_err(StorageError::from)?;
        let response = client
            .get(url.clone())
            .header(
                RANGE,
                Self::range_header(0..MetaPage::PAGE_IDS.len() as u64),
            )
            .send()
            .await
            .map_err(StorageError::from)?;
        Self::check_status(response.status())?;
        // `W/` 付きの ETag は If-Match の比較で一致しないので、送ると常に 412 になる
        let etag = response
            .headers()
            .get(ETAG)
            .filter(|etag| !etag.as_bytes().starts_with(b"W/"))
            .cloned();
        let body = response.bytes().await.map_err(StorageError::from)?;
        let meta_pages: Vec<_> = body
            .chunks(Page::SIZE)
            .take(MetaPage::PAGE_IDS.len())
            .map(Page::from_bytes)
            .collect();
        let roots = MetaPage::latest(&meta_pages, &V::type_name())?
            .ok_or(StorageError::Corrupt)?
            .roots()?;
        Ok(RemoteTree {
            client,
            url,
            etag,
            roots,
            cache: Mutex::default(),
            value: PhantomData,
        })
    }

    /// `target` と重なる領域と値を、`target` との共通部分に切り取って返す。
    pub(super) async fn get(
        &self,
        target: impl IntoIterator<Item = FlexId>,
    ) -> Result<Vec<(FlexId, V)>, Error> {
        let mut found = Vec::new();
        for target in target {
            self.visit_leaves(
                |region| region.intersection(&target).is_some(),
                |id, value| {
                    let overlap = id
                        .intersection(&target)
                        .expect("辿った葉は target と重なる");
                    found.push((overlap, V::decode(value.as_bytes())?));
                    Ok(())
                },
            )
            .await?;
        }
        Ok(found)
    }

    /// `target` と重なる領域と値を、切り取らずにそのまま返す。各領域は1回だけ返す。
    pub(super) async fn get_overlapping(
        &self,
        target: impl IntoIterator<Item = impl Into<RangeId>>,
    ) -> Result<Vec<(FlexId, V)>, Error> {
        let targets = OverlapTargets::new(target);
        let mut found = Vec::new();
        self.visit_leaves(
            |region| targets.matches(region),
            |id, value| {
                found.push((id, V::decode(value.as_bytes())?));
                Ok(())
            },
        )
        .await?;
        Ok(found)
    }

    pub(super) async fn reconstructed_time_ranges(
        &self,
        allowed_intervals: Option<&AllowedIntervals>,
    ) -> Result<Vec<(RangeId, V)>, Error> {
        let mut rows = Vec::new();
        self.visit_leaves(
            |_| true,
            |id, value| {
                rows.push((id, value));
                Ok(())
            },
        )
        .await?;
        let has_temporal_split = rows.iter().any(|(id, _)| {
            id.finer_dimensions_than(&FlexId::ROOTS[id.root_index()])
                .contains(Dimension::T)
        });
        time_reconstruct::reconstruct(rows.into_iter(), has_temporal_split, allowed_intervals)
            .map(|(range, value)| Ok((range, V::decode(value.as_bytes())?)))
            .collect()
    }

    /// [`reconstructed_time_ranges`](Self::reconstructed_time_ranges) を、全体の最大ズームレベルに揃えた [`SingleId`] へ展開する。
    pub(super) async fn flat_single_ids(
        &self,
        allowed_intervals: Option<&AllowedIntervals>,
    ) -> Result<impl Iterator<Item = (SingleId, V)> + use<V>, Error> {
        let ranges = self.reconstructed_time_ranges(allowed_intervals).await?;
        let max_z = ranges.iter().map(|(range, _)| range.z()).max();
        Ok(ranges.into_iter().flat_map(move |(range, value)| {
            let max_z = max_z.expect("要素があれば最大ズームレベルがある");
            let range = if range.z() == max_z {
                range
            } else {
                range
                    .spatial_children_at_zoom(max_z)
                    .expect("全体の最大ズームレベルは各RangeIdのズーム以上")
            };
            range.single_ids().map(move |id| (id, value.clone()))
        }))
    }

    /// 空かどうかを返す。
    pub(super) fn is_empty(&self) -> bool {
        self.roots == [None, None]
    }

    /// 値を持つ [`FlexId`] の数。
    pub(super) async fn count(&self) -> Result<usize, Error> {
        let mut count = 0usize;
        self.visit_leaves(
            |_| true,
            |_, _| {
                count += 1;
                Ok(())
            },
        )
        .await?;
        Ok(count)
    }

    /// 値を持つ [`FlexId`] の F/X/Y のズームレベルのうち、最も高いもの。空なら [`None`]。
    pub(super) async fn max_zoomlevel(&self) -> Result<Option<ZoomLevel>, Error> {
        let mut max_z: Option<ZoomLevel> = None;
        self.visit_leaves(
            |_| true,
            |id, _| {
                let z = id.spatial_max_zoomlevel();
                max_z = Some(max_z.map_or(z, |cur| cur.max(z)));
                Ok(())
            },
        )
        .await?;
        Ok(max_z)
    }

    /// `allow` を満たす領域の葉を Z-order 昇順で辿る。
    async fn visit_leaves(
        &self,
        allow: impl Fn(&FlexId) -> bool,
        mut on_leaf: impl FnMut(FlexId, EncodedValue) -> Result<(), StorageError>,
    ) -> Result<(), StorageError> {
        let mut leaves = Leaves::new(self.roots, &allow);
        while let Some(leaf) = leaves.next(&allow, |ids| self.read_pages(ids)).await {
            let (id, value) = leaf?;
            on_leaf(id, value)?;
        }
        Ok(())
    }

    /// `ids` が示すページを、`ids` の順に読み出す。
    ///
    /// 近いページを 1 つの Range にまとめ、離れた Range は並行に読む。
    async fn read_pages(&self, ids: Vec<PageId>) -> Result<Vec<Box<Page>>, StorageError> {
        let mut pages: HashMap<_, _> = {
            let mut cache = self.cache.lock().unwrap_or_else(PoisonError::into_inner);
            ids.iter()
                .filter_map(|id| Some((*id, cache.get(*id)?)))
                .collect()
        };
        let mut missing: Vec<u64> = ids
            .iter()
            .filter(|id| !pages.contains_key(*id))
            .map(|id| id.0)
            .collect();
        missing.sort_unstable();
        missing.dedup();
        let fetched = try_join_all(
            Self::coalesce(&missing)
                .into_iter()
                .map(|range| self.fetch(range)),
        )
        .await?;
        let mut cache = self.cache.lock().unwrap_or_else(PoisonError::into_inner);
        for (id, page) in fetched.into_iter().flatten() {
            cache.insert(id, page.clone());
            pages.insert(id, page);
        }
        ids.iter()
            .map(|id| pages.get(id).cloned().ok_or(StorageError::Corrupt))
            .collect()
    }

    /// 昇順の `ids` を、隙間が [`MAX_GAP_PAGES`](Self::MAX_GAP_PAGES) 以下のものどうしでまとめた範囲。
    fn coalesce(ids: &[u64]) -> Vec<Range<u64>> {
        let mut ranges: Vec<Range<u64>> = Vec::new();
        for &id in ids {
            match ranges.last_mut() {
                Some(range) if id - range.end <= Self::MAX_GAP_PAGES => range.end = id + 1,
                _ => ranges.push(id..id + 1),
            }
        }
        ranges
    }

    /// `pages` の範囲のページを 1 回のリクエストで読む。ファイルの末尾で途切れた分はゼロのページになり、
    /// 辿るとチェックサムが合わずに [`StorageError::Corrupt`] になる。
    async fn fetch(&self, pages: Range<u64>) -> Result<Vec<(PageId, Box<Page>)>, StorageError> {
        let mut request = self
            .client
            .get(self.url.clone())
            .header(RANGE, Self::range_header(pages.clone()));
        if let Some(etag) = &self.etag {
            request = request.header(IF_MATCH, etag);
        }
        let response = request.send().await?;
        Self::check_status(response.status())?;
        // If-Match に従わないサーバーでも、返した ETag が変わっていれば置き換えに気づける
        if let Some(etag) = &self.etag
            && response.headers().get(ETAG).is_some_and(|got| got != etag)
        {
            return Err(StorageError::Modified);
        }
        let skip = match response.status() {
            // Range に対応しないサーバーはファイル全体を返す
            StatusCode::OK => usize::try_from(Page::offset(PageId(pages.start)))
                .map_err(|_| StorageError::Corrupt)?,
            _ => 0,
        };
        let body = response.bytes().await?;
        let read = body
            .get(skip..)
            .unwrap_or_default()
            .chunks(Page::SIZE)
            .map(Page::from_bytes)
            .chain(iter::repeat_with(Page::new));
        Ok(pages.map(PageId).zip(read).collect())
    }

    /// `pages` の範囲のページを求める `Range` ヘッダーの値。
    fn range_header(pages: Range<u64>) -> String {
        let start = Page::offset(PageId(pages.start));
        let end = Page::offset(PageId(pages.end)) - 1;
        format!("bytes={start}-{end}")
    }

    /// 本文を読める応答か確かめる。
    fn check_status(status: StatusCode) -> Result<(), StorageError> {
        match status {
            StatusCode::OK | StatusCode::PARTIAL_CONTENT => Ok(()),
            StatusCode::PRECONDITION_FAILED => Err(StorageError::Modified),
            // 求めたページがすべてファイルの末尾より先にある
            StatusCode::RANGE_NOT_SATISFIABLE => Err(StorageError::Corrupt),
            status => Err(StorageError::Http {
                status: Some(status.as_u16()),
                message: status.to_string(),
            }),
        }
    }
}

impl<V: DiskValue + Ord> RemoteTree<V> {
    /// 全ての値の範囲 `(最小, 最大)`。空なら [`None`]。
    pub(super) async fn value_range(&self) -> Result<Option<(V, V)>, Error> {
        let mut range: Option<(V, V)> = None;
        self.visit_leaves(
            |_| true,
            |_, encoded| {
                let value = V::decode(encoded.as_bytes())?;
                range = Some(match range.take() {
                    None => (value.clone(), value),
                    Some((min, max)) => (min.min(value.clone()), max.max(value)),
                });
                Ok(())
            },
        )
        .await?;
        Ok(range)
    }
}

impl<V> fmt::Debug for RemoteTree<V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RemoteTree")
            .field("url", &self.url)
            .field("etag", &self.etag)
            .field("roots", &self.roots)
            .finish_non_exhaustive()
    }
}

impl<V: DiskValue + SafeValue + 'static> Source for RemoteTree<V> {
    type Value = V;
    type Mode = ReadAsync;

    fn read_async<'a>(
        &'a self,
        targets: &'a [RangeId],
        _token: &'a CancellationToken,
    ) -> QueryStream<'a, V> {
        Box::pin(Leaves::stream(self.roots, targets, move |ids| {
            self.read_pages(ids)
        }))
    }

    fn location(&self) -> Option<crate::query::plan::Location> {
        Some(crate::query::plan::Location::Url(self.url.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::collection::http::{SpatialIdMap, SpatialIdSet};

    #[test]
    fn set_and_unit_map_roundtrip() {
        let tree = RemoteTree::<()> {
            client: Client::new(),
            url: Url::parse("https://example.com/test.sid").unwrap(),
            etag: None,
            roots: [None, None],
            cache: Mutex::default(),
            value: PhantomData,
        };
        let set = SpatialIdSet { inner: tree };
        assert!(set.is_empty());

        let map = SpatialIdMap::<()>::from(set);
        assert!(map.is_empty());

        let set = SpatialIdSet::from(map);
        assert!(set.is_empty());
    }
}
