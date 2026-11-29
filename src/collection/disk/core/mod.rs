mod compact;
mod edit;
mod impls;
mod iter;
mod leaves;
mod meta_page;
mod node;
mod node_page;
pub use self::iter::Iter;
pub(crate) use self::node::EncodedValue;
use self::{edit::Op, leaves::Leaves, meta_page::MetaPage, node::Node, node_page::NodePage};
use crate::collection::disk::{DiskValue, IoStats, io::PagedFile, page::Page, page::PageId};
use crate::collection::time_reconstruct;
use crate::id::{dimension::Dimension, flex_id::ops::OverlapTargets};
use crate::{AllowedIntervals, Error, FlexId, StorageError};
use crate::{RangeId, SingleId, ZoomLevel};
use alloc::{boxed::Box, vec::Vec};
use core::{marker::PhantomData, mem};
use std::{collections::HashMap, path::Path};

#[derive(Debug)]
pub(crate) struct FlexTreeCore<V> {
    file: PagedFile,
    /// 最後にコミットした世代。
    generation: u64,
    /// [`FlexId::ROOTS`] の各領域を受け持つルートのページ。値がなければ [`None`]。
    roots: [Option<PageId>; 2],
    /// 最後にコミットしたときの [`roots`](Self::roots)。[`abort`](Self::abort) で戻す先。
    committed_roots: [Option<PageId>; 2],
    /// [`DiskValue::type_name`] のチェックサム。
    value_type: u32,
    /// 読んだページと書いたページの Node。ページは書き足すだけで中身が変わらないので、
    /// ページ番号を詰め直す [`compact`](Self::compact) のときだけ捨てればよい。
    cache: HashMap<PageId, Node>,
    /// [`store`](Self::store) で分けて、まだファイルへ書いていないページ。
    unwritten: Vec<(PageId, Box<NodePage>)>,
    value: PhantomData<fn() -> V>,
}

impl<V: DiskValue> FlexTreeCore<V> {
    /// [`cache`](Self::cache) に持つページ数の上限。
    const CACHE_PAGES: usize = 1024;

    pub async fn open(path: impl AsRef<Path>) -> Result<Self, Error> {
        let mut file = PagedFile::open(path).await?;
        let meta_page_count = MetaPage::PAGE_IDS.len() as u64;
        let meta_pages = file
            .read_many(&MetaPage::PAGE_IDS[..file.len().min(meta_page_count) as usize])
            .await?;

        // このファイルが新規作成されたものなのか判定する
        let is_new_file =
            file.len() <= meta_page_count && meta_pages.iter().all(|page| page.is_zeroed());

        file.reserve(meta_page_count);

        let value_type = MetaPage::value_type::<V>();

        let (generation, roots) = match MetaPage::latest(&meta_pages, value_type)? {
            Some(meta) => (meta.generation(), meta.roots()?),
            None if is_new_file => {
                Self::write_meta_page(&file, &MetaPage::new(0, [None, None], value_type)).await?;
                (0, [None, None])
            }
            None => return Err(StorageError::Corrupt.into()),
        };

        Ok(FlexTreeCore {
            file,
            generation,
            roots,
            committed_roots: roots,
            value_type,
            cache: HashMap::new(),
            unwritten: Vec::new(),
            value: PhantomData,
        })
    }

    /// `target` の領域に `value` を書き込む。既に値がある場所は上書きする。
    pub async fn insert(
        &mut self,
        target: impl IntoIterator<Item = FlexId>,
        value: V,
    ) -> Result<(), Error> {
        let value = EncodedValue::encode(&value)?;
        Ok(self.edit(target, Op::Insert(value)).await?)
    }

    /// `target` の領域のうち、まだ値のない場所にだけ `value` を書き込む。
    pub async fn upsert(
        &mut self,
        target: impl IntoIterator<Item = FlexId>,
        value: V,
    ) -> Result<(), Error> {
        let value = EncodedValue::encode(&value)?;
        Ok(self.edit(target, Op::Upsert(value)).await?)
    }

    /// `target` の領域を空にし、取り除いた領域と値を、`target` との共通部分に切り取って返す。
    ///
    /// 並びは [`FlexId::ROOTS`] の領域ごとで、その中は `target` の順。
    pub async fn remove(
        &mut self,
        target: impl IntoIterator<Item = FlexId>,
    ) -> Result<Vec<(FlexId, V)>, Error> {
        let mut removed = Vec::new();
        self.edit(target, Op::Remove(&mut removed)).await?;
        Ok(removed)
    }

    /// `target` と重なる領域と値を、`target` との共通部分に切り取って返す。
    pub async fn get(
        &self,
        target: impl IntoIterator<Item = FlexId>,
    ) -> Result<Vec<(FlexId, V)>, Error> {
        let mut found = Vec::new();
        let mut roots: [Option<Node>; 2] = [None, None];
        for target in target {
            let i = target.root_index();
            let root = match &mut roots[i] {
                Some(root) => root,
                slot => {
                    let Some(page_id) = self.roots[i] else {
                        continue;
                    };
                    slot.insert(self.read_page(page_id).await?)
                }
            };
            self.collect(root, FlexId::ROOTS[i], &target, &mut found)
                .await?;
        }
        Ok(found)
    }

    /// `target` と重なる領域と値を、切り取らずにそのまま返す。各領域は1回だけ返す。
    pub async fn get_overlapping(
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

    /// [`get_overlapping`](Self::get_overlapping) と同じ領域と値を同じ順に返すが、ページを同期的に読みながら 1 件ずつ返す。
    pub fn get_overlapping_sync(&self, targets: &[RangeId]) -> Iter<'_, V> {
        Iter::new(self, Self::overlap_targets(targets))
    }

    /// `targets` と重なる領域だけを辿るための判定。全体が対象なら [`None`] を返し、Node ごとの交差判定を省いて全件を辿らせる。
    fn overlap_targets(targets: &[RangeId]) -> Option<OverlapTargets> {
        (!targets.contains(&RangeId::WHOLE)).then(|| OverlapTargets::new(targets.iter().copied()))
    }

    /// 値を持つ領域と値を、ページ単位で同期的に読み出しながら返すイテレーター。
    pub fn iter(&self) -> Iter<'_, V> {
        Iter::new(self, None)
    }

    /// ここまでの変更をファイルに残す。
    pub async fn commit(&mut self) -> Result<(), Error> {
        self.file.sync().await?;
        Ok(self.write_meta(self.generation + 1).await?)
    }

    /// 最後のコミット以降の変更を捨て、直前のコミットの状態に戻す。
    pub fn abort(&mut self) {
        self.roots = self.committed_roots;
    }

    /// ファイルを閉じる。コミットしていない変更は捨てる。
    pub async fn close(self) -> Result<(), Error> {
        Ok(self.file.close().await?)
    }

    pub async fn reconstructed_time_ranges(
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
    pub async fn flat_single_ids(
        &self,
        allowed_intervals: Option<&AllowedIntervals>,
    ) -> Result<impl Iterator<Item = (SingleId, V)> + use<V>, Error>
    where
        V: Clone,
    {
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

    /// 領域 `this` の `node` のうち `target` と重なる領域と値を、`target` との共通部分に切り取って `found` に足す。
    async fn collect(
        &self,
        node: &Node,
        this: FlexId,
        target: &FlexId,
        found: &mut Vec<(FlexId, V)>,
    ) -> Result<(), StorageError> {
        let Some(overlap) = this.intersection(target) else {
            return Ok(());
        };
        match node {
            Node::Value(value) => found.push((overlap, V::decode(value.as_bytes())?)),
            Node::RefPage { page_id, .. } => {
                let child = self.read_page(*page_id).await?;
                Box::pin(self.collect(&child, this, target, found)).await?;
            }
            Node::Branch { .. } | Node::Skip { .. } => {
                for (child, region) in node.children(&this)? {
                    Box::pin(self.collect(child, region, target, found)).await?;
                }
            }
        }
        Ok(())
    }

    /// 空かどうかを返す。
    pub fn is_empty(&self) -> bool {
        self.roots == [None, None]
    }

    pub fn stats(&self) -> IoStats {
        self.file.stats()
    }

    pub fn file_size(&self) -> u64 {
        self.file.len() * Page::SIZE as u64
    }

    /// 全ての値を消す。永続化するには [`commit`](Self::commit) を呼ぶ。
    pub fn clear(&mut self) {
        self.roots = [None, None];
    }

    /// 値を持つ [`FlexId`] の数。
    pub async fn count(&self) -> Result<usize, Error> {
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
    pub async fn max_zoomlevel(&self) -> Result<Option<ZoomLevel>, Error> {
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
        let file = &self.file;
        while let Some(leaf) = leaves
            .next(&allow, |ids| async move { file.read_many(&ids).await })
            .await
        {
            let (id, value) = leaf?;
            on_leaf(id, value)?;
        }
        Ok(())
    }

    /// 世代 `generation` のメタページに今のルートを書き、永続化する。
    async fn write_meta(&mut self, generation: u64) -> Result<(), StorageError> {
        let meta = MetaPage::new(generation, self.roots, self.value_type);
        Self::write_meta_page(&self.file, &meta).await?;
        self.generation = generation;
        self.committed_roots = self.roots;
        Ok(())
    }

    /// `meta` をメタページに書き、永続化する。
    async fn write_meta_page(file: &PagedFile, meta: &MetaPage) -> Result<(), StorageError> {
        let (page_id, page) = meta.encode();
        file.write(page_id, page).await?;
        file.sync().await
    }

    /// `target` の領域に `op` を施す。
    async fn edit(
        &mut self,
        target: impl IntoIterator<Item = FlexId>,
        mut op: Op<'_, V>,
    ) -> Result<(), StorageError> {
        // 前の編集が途中で失敗して、書かずに残ったページを捨てる
        self.unwritten.clear();
        // 書き足すたびに古くなったページもキャッシュに残り続けるので、上限を超えたらまとめて捨てる
        if self.cache.len() > Self::CACHE_PAGES {
            self.cache.clear();
        }
        let mut roots = self.roots;
        for ((root, region), targets) in roots
            .iter_mut()
            .zip(&FlexId::ROOTS)
            .zip(FlexId::group_by_root(target))
        {
            if targets.is_empty() {
                continue;
            }
            // ルートのページは書き換えると使われなくなるので、複製せずにキャッシュから取り出す
            let mut node = match *root {
                Some(page_id) => Some(match self.cache.remove(&page_id) {
                    Some(node) => node,
                    None => self.read_page(page_id).await?,
                }),
                None => None,
            };
            let mut changed = false;
            for target in &targets {
                let (edited, did_change) = self.edit_node(node, region, target, &mut op).await?;
                node = edited;
                changed |= did_change;
            }
            match (changed, *root, node) {
                (true, _, node) => *root = node.map(|node| self.store(node)),
                (false, Some(page_id), Some(node)) => {
                    self.cache.insert(page_id, node);
                }
                (false, _, _) => {}
            }
        }
        let pages = mem::take(&mut self.unwritten)
            .into_iter()
            .map(|(page_id, node_page)| (page_id, Page::of(&*node_page)))
            .collect();
        self.file.write_many(pages).await?;
        self.roots = roots;
        Ok(())
    }

    /// `node` をページに収まるよう分け、ルートのページ番号を返す。
    ///
    /// 分けたページは [`edit`](Self::edit) の終わりにまとめて書くので、それまではキャッシュから読む。
    fn store(&mut self, node: Node) -> PageId {
        if let Node::RefPage { page_id, .. } = node {
            return page_id;
        }
        let (root_id, node_pages) = NodePage::split(node, || self.file.alloc());
        for (page_id, node) in node_pages {
            self.unwritten.push((page_id, NodePage::encode(&node)));
            self.cache.insert(page_id, node);
        }
        root_id
    }

    /// ページ `page_id` の Node を読み出す。
    async fn read_page(&self, page_id: PageId) -> Result<Node, StorageError> {
        NodePage::read(&*self.file.read(page_id).await?)
    }
}

impl<V: DiskValue + Ord + Clone> FlexTreeCore<V> {
    /// 全ての値の範囲 `(最小, 最大)`。空なら [`None`]。
    pub async fn value_range(&self) -> Result<Option<(V, V)>, Error> {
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
