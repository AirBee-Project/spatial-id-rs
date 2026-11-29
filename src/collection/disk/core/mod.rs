mod compact;
mod edit;
mod iter;
mod node;
mod node_page;
pub use self::iter::Iter;
pub(crate) use self::node::EncodedValue;
use self::{edit::Op, iter::Leaves, iter::Step, node::Node, node_page::NodePage};
use crate::collection::disk::{DiskValue, io::Page, io::PageId, io::PagedFile};
use crate::collection::time_reconstruct;
use crate::id::{dimension::Dimension, flex_id::ops::OverlapTargets};
use crate::{AllowedIntervals, DiskError, Error, FlexId};
use crate::{RangeId, SingleId, ZoomLevel};
use alloc::{boxed::Box, vec::Vec};
use compio::buf::IoBuf;
use core::marker::PhantomData;
use std::{collections::HashMap, path::Path};
use zerocopy::byteorder::{BigEndian, U32, U64};
use zerocopy::{FromBytes, Immutable, IntoBytes, KnownLayout};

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
    value: PhantomData<fn() -> V>,
}

impl<V: DiskValue> FlexTreeCore<V> {
    pub async fn open(path: impl AsRef<Path>) -> Result<Self, Error> {
        let mut file = PagedFile::open(path).await?;
        let meta_page_count = MetaPage::PAGE_IDS.len() as u64;
        let meta_pages = file
            .read_many(&MetaPage::PAGE_IDS[..file.len().min(meta_page_count) as usize])
            .await?;

        let latest_meta = meta_pages
            .iter()
            .filter_map(|page| page.try_head_as::<MetaPage>().ok())
            .max_by_key(|meta| meta.generation.get())
            .cloned();

        // このファイルが新規作成されたものなのか判定する
        let is_new_file = file.len() <= meta_page_count
            && meta_pages
                .iter()
                .all(|page| page.as_init().iter().all(|&byte| byte == 0));

        file.reserve(meta_page_count);

        let value_type = crc32c::crc32c(V::type_name().as_bytes());

        let (generation, roots) = match latest_meta {
            Some(meta) if meta.value_type.get() != value_type => {
                return Err(DiskError::Incompatible.into());
            }
            Some(meta) => (meta.generation.get(), meta.roots()?),
            None if is_new_file => {
                MetaPage::write(&file, 0, [None, None], value_type).await?;
                (0, [None, None])
            }
            None => return Err(DiskError::Corrupt.into()),
        };

        Ok(FlexTreeCore {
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

    /// 値を持つ領域と値を、ページ単位で同期的に読み出しながら返すイテレーター。
    pub fn iter(&self) -> Iter<'_, V> {
        Iter::new(self)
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
    ) -> Result<(), DiskError> {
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
        mut on_leaf: impl FnMut(FlexId, EncodedValue) -> Result<(), DiskError>,
    ) -> Result<(), DiskError> {
        let mut leaves = Leaves::new(self.roots, &allow);
        loop {
            match leaves.step(&allow)? {
                Step::Leaf(id, value) => on_leaf(id, value)?,
                Step::Read(pages) => {
                    let pages = self.file.read_many(&pages).await?;
                    leaves.supply(
                        pages
                            .iter()
                            .map(|page| NodePage::read(page))
                            .collect::<Result<_, _>>()?,
                    );
                }
                Step::Done => return Ok(()),
            }
        }
    }

    /// 世代 `generation` のメタページに今のルートを書き、永続化する。
    async fn write_meta(&mut self, generation: u64) -> Result<(), DiskError> {
        MetaPage::write(&self.file, generation, self.roots, self.value_type).await?;
        self.generation = generation;
        self.committed_roots = self.roots;
        Ok(())
    }

    /// `target` の領域に `op` を施す。
    async fn edit(
        &mut self,
        target: impl IntoIterator<Item = FlexId>,
        mut op: Op<'_, V>,
    ) -> Result<(), DiskError> {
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
                *root = match node {
                    Some(node) => Some(self.store(node).await?),
                    None => None,
                };
            }
        }
        self.roots = roots;
        Ok(())
    }

    /// `node` をページに収まるよう分けて書き、ルートのページ番号を返す。
    async fn store(&mut self, node: Node) -> Result<PageId, DiskError> {
        if let Node::RefPage { page_id, .. } = node {
            return Ok(page_id);
        }
        let (root_id, node_pages) = NodePage::split(node, || self.file.alloc());
        for (page_id, node_page) in node_pages {
            self.file.write(page_id, Page::of(&*node_page)).await?;
        }
        Ok(root_id)
    }

    /// ページ `page_id` の Node を読み出す。
    async fn read_page(&self, page_id: PageId) -> Result<Node, DiskError> {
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

/// コミットのたびに書く、ルートの位置を残すページ。
/// ファイル先頭の 2 ページに世代の偶奇で交互に書く。書いている途中で落ちてもチェックサムが合わなくなるだけで、
/// もう一方に直前のコミットが残る。
#[derive(Clone, FromBytes, IntoBytes, Immutable, KnownLayout)]
#[repr(C)]
struct MetaPage {
    generation: U64<BigEndian>,
    /// [`FlexId::ROOTS`] の各領域のルートのページ番号。0 はメタページの位置でルートには使われないので、ルートがないことを表す。
    roots: [U64<BigEndian>; 2],
    /// 値の型名
    value_type: U32<BigEndian>,
}

impl MetaPage {
    /// メタページを置く 2 ページ。
    const PAGE_IDS: [PageId; 2] = [PageId(0), PageId(1)];

    fn new(generation: u64, roots: [Option<PageId>; 2], value_type: u32) -> Self {
        MetaPage {
            generation: U64::new(generation),
            roots: roots.map(|root| U64::new(root.map_or(0, |page_id| page_id.0))),
            value_type: U32::new(value_type),
        }
    }

    /// 世代 `generation` のメタページを書き、永続化する。
    async fn write(
        file: &PagedFile,
        generation: u64,
        roots: [Option<PageId>; 2],
        value_type: u32,
    ) -> Result<(), DiskError> {
        let meta_page_id = Self::PAGE_IDS[(generation % 2) as usize];
        let meta = Self::new(generation, roots, value_type);
        file.write(meta_page_id, Page::of(&meta)).await?;
        file.sync().await
    }

    /// 各領域のルートのページ。ルートがなければ [`None`]。メタページを指していれば [`DiskError::Corrupt`] を返す。
    fn roots(&self) -> Result<[Option<PageId>; 2], DiskError> {
        let [upper, lower] = self.roots.map(|root| match PageId(root.get()) {
            PageId(0) => Ok(None),
            page_id => page_id.node_page().map(Some),
        });
        Ok([upper?, lower?])
    }
}

impl PageId {
    /// Node を置けるページなら自身を返す。メタページなら [`DiskError::Corrupt`] を返す。
    fn node_page(self) -> Result<Self, DiskError> {
        if MetaPage::PAGE_IDS.contains(&self) {
            Err(DiskError::Corrupt)
        } else {
            Ok(self)
        }
    }
}
