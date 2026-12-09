mod compact;
mod edit;
mod impls;
mod iter;
mod overlay;
pub use self::iter::Iter;
use self::{edit::Op, overlay::Overlay};
use crate::collection::disk::{IoStats, io::PagedFile};
use crate::collection::format::{DiskValue, EncodedValue, Leaves, MetaPage};
use crate::collection::format::{Node, NodePage, Page, PageId};
use crate::collection::{mem, time_reconstruct};
use crate::id::{dimension::Dimension, flex_id::ops::OverlapTargets};
use crate::{AllowedIntervals, Error, FlexId, StorageError};
use crate::{RangeId, SingleId, ZoomLevel};
use alloc::{boxed::Box, string::String, vec::Vec};
use core::task::{Context, Poll, Waker};
use core::{future, marker::PhantomData, pin::pin};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};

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
    /// まだファイルの木に入れていない insert。読み出しはファイルの木にこれを重ねて辿る。
    buffer: mem::core::FlexTreeCore<EncodedValue>,
    /// 読み出しのために [`buffer`](Self::buffer) をファイルの木に重ねて預けたときのルート。
    /// 次に変更するときに [`roots`](Self::roots) にして、[`buffer`](Self::buffer) を空にする。
    // 読み出しは &self なので Mutex に入れる。中で待たないので、std の Mutex でよい
    applied: Mutex<Option<[Option<PageId>; 2]>>,
    /// [`DiskValue::type_name`]。
    value_type: String,
    /// 開いたときに渡されたパス。`QueryPlan` の JSON に入力源の既定の場所として書く。
    path: std::path::PathBuf,
    value: PhantomData<fn() -> V>,
}

impl<V: DiskValue> FlexTreeCore<V> {
    /// [`buffer`](Self::buffer) にためる、値を持つ [`FlexId`] の数の上限。
    const BUFFER_CAPACITY: usize = 1 << 16;

    pub async fn open(path: impl AsRef<Path>) -> Result<Self, Error> {
        let path = path.as_ref().to_path_buf();
        let mut file = PagedFile::open(&path).await?;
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
            path,
            buffer: mem::core::FlexTreeCore::default(),
            applied: Mutex::default(),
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
        // 読み出しで重ねたルートがあれば、先にそれを使う。buffer を変えると、そのルートが中身と合わなくなる
        if self.applied_mut().is_some() {
            self.apply_buffer().await?;
        }
        // 1件ずつファイルの木を編集すると、通るページの復号と符号化を毎回やり直すので、メモリ上の木にためてまとめて入れる
        self.buffer.insert(target, value);
        if self.buffer.count() >= Self::BUFFER_CAPACITY {
            self.apply_buffer().await?;
        }
        Ok(())
    }

    /// `target` の領域のうち、まだ値のない場所にだけ `value` を書き込む。
    pub async fn upsert(
        &mut self,
        target: impl IntoIterator<Item = FlexId>,
        value: V,
    ) -> Result<(), Error> {
        let value = EncodedValue::encode(&value)?;
        self.apply_buffer().await?;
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
        self.apply_buffer().await?;
        self.edit(target, Op::Remove(&mut removed)).await?;
        Ok(removed)
    }

    /// `target` と重なる領域と値を、`target` との共通部分に切り取って返す。
    pub async fn get(
        &self,
        target: impl IntoIterator<Item = FlexId>,
    ) -> Result<Vec<(FlexId, V)>, Error> {
        let mut found = Vec::new();
        let root_pages = self.read_roots().await?;
        let mut roots: [Option<Node>; 2] = [None, None];
        for target in target {
            let i = target.root_index();
            let root = match &mut roots[i] {
                Some(root) => root,
                slot => {
                    let Some(page_id) = root_pages[i] else {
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
        self.apply_buffer().await?;
        self.file.flush(&self.staged_pages_in_use().await?).await?;
        self.file.sync().await?;
        Ok(self.write_meta(self.generation + 1).await?)
    }

    /// 最後のコミット以降の変更を捨て、直前のコミットの状態に戻す。
    pub fn abort(&mut self) {
        self.roots = self.committed_roots;
        self.buffer.clear();
        *self.applied_mut() = None;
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
        self.roots == [None, None] && self.buffer.is_empty()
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
        self.buffer.clear();
        *self.applied_mut() = None;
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
        let mut leaves = Leaves::new(self.read_roots().await?, &allow);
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

    /// [`buffer`](Self::buffer) をファイルの木に入れ、空にする。
    pub(super) async fn apply_buffer(&mut self) -> Result<(), StorageError> {
        if self.buffer.is_empty() {
            return Ok(());
        }
        self.roots = self.read_roots().await?;
        self.buffer.clear();
        *self.applied_mut() = None;
        self.flush_if_full().await
    }

    /// 読み出しで辿る木のルート（[`FlexId::ROOTS`] の順）。
    ///
    /// [`buffer`](Self::buffer) があれば、ファイルの木に重ねて預けたルートを返し、[`applied`](Self::applied) に覚えておく。
    async fn read_roots(&self) -> Result<[Option<PageId>; 2], StorageError> {
        if self.buffer.is_empty() {
            return Ok(self.roots);
        }
        if let Some(roots) = *self.applied() {
            return Ok(roots);
        }
        let overlaid = self.overlay_buffer().await?;
        Ok(self.stage_applied(overlaid))
    }

    /// [`read_roots`](Self::read_roots) と同じだが、ページを同期的に読む。
    fn read_roots_sync(&self) -> Result<[Option<PageId>; 2], StorageError> {
        if self.buffer.is_empty() {
            return Ok(self.roots);
        }
        if let Some(roots) = *self.applied() {
            return Ok(roots);
        }
        let overlaid = self.overlay_buffer_sync()?;
        Ok(self.stage_applied(overlaid))
    }

    /// [`buffer`](Self::buffer) を重ねたルート `overlaid` を預け、[`applied`](Self::applied) に覚えたルートを返す。
    fn stage_applied(&self, overlaid: [Option<Node>; 2]) -> [Option<PageId>; 2] {
        let roots = overlaid.map(|root| root.map(|node| self.store(node)));
        // 同時に読んだほかの呼び出しが先に覚えていても、どちらも同じ中身なので上書きしてよい
        *self.applied() = Some(roots);
        roots
    }

    fn applied(&self) -> MutexGuard<'_, Option<[Option<PageId>; 2]>> {
        // 覚えるのは書き終えたルートだけなので、ほかの呼び出しが panic しても中身は正しい
        self.applied.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn applied_mut(&mut self) -> &mut Option<[Option<PageId>; 2]> {
        self.applied
            .get_mut()
            .unwrap_or_else(PoisonError::into_inner)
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
    fn store(&self, node: Node) -> PageId {
        if let Node::RefPage { page_id, .. } = node {
            return page_id;
        }
        let (root_id, node_pages) = NodePage::split(node, || self.file.alloc());
        for (page_id, node_page) in node_pages {
            self.file.stage(page_id, Page::of(&*node_page));
        }
        root_id
    }

    /// ファイルの木に [`buffer`](Self::buffer) を重ねたルート（[`FlexId::ROOTS`] の順）。
    async fn overlay_buffer(&self) -> Result<[Option<Node>; 2], StorageError> {
        let top = self.buffer.to_disk_roots();
        Overlay::new(|page_id| self.read_page(page_id))
            .roots(self.roots, top)
            .await
    }

    /// [`overlay_buffer`](Self::overlay_buffer) と同じだが、ページを同期的に読む。
    fn overlay_buffer_sync(&self) -> Result<[Option<Node>; 2], StorageError> {
        let top = self.buffer.to_disk_roots();
        let load = |page_id| {
            let page = self.file.read_many_sync(&[page_id]);
            future::ready(page.and_then(|pages| NodePage::read(&pages[0])))
        };
        let mut overlay = Overlay::new(load);
        let overlaid = pin!(overlay.roots(self.roots, top));
        // ページを読む Future はすぐに終わるので、一度 poll すれば重ね終わる
        match overlaid.poll(&mut Context::from_waker(Waker::noop())) {
            Poll::Ready(overlaid) => overlaid,
            Poll::Pending => unreachable!("待つ Future を渡していない"),
        }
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
