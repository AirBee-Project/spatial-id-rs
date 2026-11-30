mod compact;
mod edit;
mod impls;
mod iter;
use self::edit::Op;
pub use self::iter::Iter;
use crate::collection::disk::{IoStats, io::PagedFile};
use crate::collection::format::{DiskValue, EncodedValue, Leaves, MetaPage};
use crate::collection::format::{Node, NodePage, Page, PageId};
use crate::collection::time_reconstruct;
use crate::id::{dimension::Dimension, flex_id::ops::OverlapTargets};
use crate::{AllowedIntervals, Error, FlexId, StorageError};
use crate::{RangeId, SingleId, ZoomLevel};
use alloc::{boxed::Box, string::String, vec::Vec};
use core::marker::PhantomData;
use std::collections::{HashMap, HashSet};
use std::path::Path;

#[derive(Debug)]
pub(crate) struct FlexTreeCore<V> {
    file: PagedFile,
    /// 最後にコミットした世代。
    generation: u64,
    /// [`FlexId::ROOTS`] の各領域を受け持つルートのページ。値がなければ [`None`]。
    roots: [Option<PageId>; 2],
    /// 最後にコミットしたときの [`roots`](Self::roots)。[`abort`](Self::abort) で戻す先。
    committed_roots: [Option<PageId>; 2],
    /// 最後にコミットしたときの、割り当て済みのページ数。[`abort`](Self::abort) で戻す先。
    committed_len: u64,
    /// [`DiskValue::type_name`]。
    value_type: String,
    value: PhantomData<fn() -> V>,
}

impl<V: DiskValue> FlexTreeCore<V> {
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

        let value_type = V::type_name();

        let (generation, roots) = match MetaPage::latest(&meta_pages, &value_type)? {
            Some(meta) => (meta.generation(), meta.roots()?),
            None if is_new_file => {
                let meta = MetaPage::new(0, [None, None], &value_type)?;
                Self::write_meta_page(&file, &meta).await?;
                (0, [None, None])
            }
            None => return Err(StorageError::Corrupt.into()),
        };

        Ok(FlexTreeCore {
            committed_len: file.len(),
            file,
            generation,
            roots,
            committed_roots: roots,
            value_type,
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
        Iter::new(self, Leaves::overlap_targets(targets))
    }

    /// 値を持つ領域と値を、ページ単位で同期的に読み出しながら返すイテレーター。
    pub fn iter(&self) -> Iter<'_, V> {
        Iter::new(self, None)
    }

    /// ここまでの変更をファイルに残す。
    ///
    /// 変更で預けたページのうち、今のルートから辿れるものだけをまとめて書く。
    pub async fn commit(&mut self) -> Result<(), Error> {
        self.file.flush(&self.staged_pages_in_use().await?).await?;
        self.file.sync().await?;
        Ok(self.write_meta(self.generation + 1).await?)
    }

    /// 最後のコミット以降の変更を捨て、直前のコミットの状態に戻す。
    pub fn abort(&mut self) {
        self.roots = self.committed_roots;
        self.file.discard(self.committed_len);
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
        let meta = MetaPage::new(generation, self.roots, &self.value_type)?;
        Self::write_meta_page(&self.file, &meta).await?;
        self.generation = generation;
        self.committed_roots = self.roots;
        self.committed_len = self.file.len();
        Ok(())
    }

    /// 今のルートから辿れる、預けたままのページ。
    ///
    /// 預けたページが指すのは預けたページか書いたページで、書いたページは預けたページを指さないので、
    /// 預けたページの中だけを辿ればよい。
    async fn staged_pages_in_use(&self) -> Result<Vec<PageId>, StorageError> {
        let mut found = Vec::new();
        let mut seen = HashSet::new();
        let mut stack: Vec<PageId> = self.roots.iter().flatten().copied().collect();
        while let Some(page_id) = stack.pop() {
            if !self.file.is_staged(page_id) || !seen.insert(page_id) {
                continue;
            }
            found.push(page_id);
            self.read_page(page_id)
                .await?
                .for_each_ref_page(&mut |child| stack.push(*child));
        }
        Ok(found)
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
        let mut roots = self.roots;
        let mut pages = HashMap::new();
        for ((root, region), targets) in roots
            .iter_mut()
            .zip(&FlexId::ROOTS)
            .zip(FlexId::group_by_root(target))
        {
            if targets.is_empty() {
                continue;
            }
            let mut node = match *root {
                Some(page_id) => Some(self.read_page(page_id).await?),
                None => None,
            };
            let mut changed = false;
            for target in &targets {
                let (edited, did_change) = self
                    .edit_node(node, region, target, &mut op, &mut pages)
                    .await?;
                node = edited;
                changed |= did_change;
            }
            if changed {
                *root = node.map(|node| self.store(node));
            }
        }
        self.roots = roots;
        self.flush_if_full().await
    }

    /// 全ての値を、ルートが `roots`（[`FlexId::ROOTS`] の順）の木の値に置き換える。永続化するには [`commit`](Self::commit) を呼ぶ。
    pub async fn replace(&mut self, roots: [Option<Node>; 2]) -> Result<(), Error> {
        self.roots = roots.map(|root| root.map(|node| self.store(node)));
        Ok(self.flush_if_full().await?)
    }

    /// 預けたページが上限に達していれば、今のルートから辿れるものを書き出し、残りを捨てる。
    ///
    /// 新しいルートを [`roots`](Self::roots) に入れてから呼ぶ。入れる前に辿ると、編集中のページに辿り着けずに捨ててしまう。
    async fn flush_if_full(&self) -> Result<(), StorageError> {
        if self.file.is_staged_full() {
            self.file.flush(&self.staged_pages_in_use().await?).await?;
        }
        Ok(())
    }

    /// `node` をページに収まるよう分けて預け、ルートのページ番号を返す。ファイルには [`commit`](Self::commit) で書く。
    fn store(&mut self, node: Node) -> PageId {
        if let Node::RefPage { page_id, .. } = node {
            return page_id;
        }
        let (root_id, node_pages) = NodePage::split(node, || self.file.alloc());
        for (page_id, node_page) in node_pages {
            self.file.stage(page_id, Page::of(&*node_page));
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
