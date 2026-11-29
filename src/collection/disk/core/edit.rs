use super::{FlexTreeCore, node::EncodedValue, node::Node, node_page::NodePage};
use crate::collection::disk::{DiskValue, page::PageId};
use crate::id::dimension::{Dimension, DimensionSet};
use crate::{FlexId, StorageError};
use alloc::{boxed::Box, vec::Vec};
use std::collections::HashMap;

/// 領域への操作。意味は [`SpatialIdMap`](crate::SpatialIdMap) の同名の操作と同じ。
pub(super) enum Op<'a, V> {
    /// 値を書き込む。既に値がある場所は上書きする。
    Insert(EncodedValue),
    /// まだ値のない場所にだけ値を書き込む。
    Upsert(EncodedValue),
    /// 空にし、取り除いた領域と値を積む。
    Remove(&'a mut Vec<(FlexId, V)>),
}

impl<V: DiskValue> FlexTreeCore<V> {
    pub(super) async fn edit_node(
        &mut self,
        node: Option<Node>,
        this: &FlexId,
        target: &FlexId,
        op: &mut Op<'_, V>,
        pages: &mut HashMap<PageId, Node>,
    ) -> Result<(Option<Node>, bool), StorageError> {
        let Some(node) = node else {
            return match op {
                Op::Remove(_) => Ok((None, false)),
                Op::Insert(value) | Op::Upsert(value) => {
                    Ok((Some(Node::Value(value.clone()).rebase(target, this)?), true))
                }
            };
        };

        if target == this {
            match op {
                Op::Insert(value) => {
                    // 中身が Value だけのページを指す RefPage もあるので、Value かどうかではなく中身で比べる。
                    // 中身が同じなのに変更ありとすると、片側だけ編集した両側を比べずに割ったままにしてしまう
                    let value = Node::Value(value.clone());
                    if self.same_content(&node, &value, pages).await? {
                        return Ok((Some(node), false));
                    }
                    return Ok((Some(value), true));
                }
                Op::Remove(removed) => {
                    self.collect(&node, *this, this, removed).await?;
                    return Ok((None, true));
                }
                Op::Upsert(_) => {}
            }
        }

        let node = match node {
            Node::Value(old) if matches!(op, Op::Upsert(_)) => {
                return Ok((Some(Node::Value(old)), false));
            }
            Node::Value(old) if matches!(op, Op::Insert(value) if *value == old) => {
                return Ok((Some(Node::Value(old)), false));
            }
            Node::Skip { path, child } => {
                let region = path.to_absolute(this).map_err(|_| StorageError::Corrupt)?;
                if matches!(op, Op::Remove(_)) && !region.intersects(target) {
                    return Ok((Some(Node::Skip { path, child }), false));
                }
                let at = this.common_descent(
                    (&region, child.split_dimensions()),
                    (target, DimensionSet::EMPTY),
                );
                if at != *this {
                    let child = (*child).rebase(&region, &at)?;
                    let (edited, changed) =
                        Box::pin(self.edit_node(Some(child), &at, target, op, pages)).await?;
                    return Ok((edited.map(|n| n.rebase(&at, this)).transpose()?, changed));
                }
                Node::Skip { path, child }
            }
            node => node,
        };

        let splits = node.split_dimensions();
        let dimension = this.coarsest_dimension_in(splits | target.finer_dimensions_than(this));
        // 割る次元がない（中身が Value の RefPage の領域全体へ Upsert する）ときも、行き先を読んで中身で決める
        if let Node::RefPage { page_id, .. } = node
            && dimension.is_none_or(|dimension| splits.contains(dimension))
        {
            let loaded = self.load(page_id, pages).await?;
            let (edited, changed) =
                Box::pin(self.edit_node(Some(loaded), this, target, op, pages)).await?;
            return Ok(if changed {
                (edited, true)
            } else {
                (Some(node), false)
            });
        }
        let dimension = dimension.ok_or(StorageError::Corrupt)?;
        if !splits.contains(dimension) {
            return self
                .edit_one_side(node, this, dimension, target, op, pages)
                .await;
        }

        // `dimension` を割っている Node は、`dimension` より粗い次元を子孫が割る非正規形の木でも
        // 子の座標がずれないよう、自身が割る次元で降りる。
        let (dimension, halves) = match node {
            Node::Branch {
                dimension,
                lower,
                upper,
                ..
            } => (dimension, [Some(*lower), Some(*upper)]),
            Node::Skip { path, child } => {
                let region = path.to_absolute(this).map_err(|_| StorageError::Corrupt)?;
                let dimension = this
                    .coarsest_dimension_in(path.deeper_dimensions())
                    .ok_or(StorageError::Corrupt)?;
                let side = this.side_toward(dimension, &region) as usize;
                let half = this.halves(dimension).ok_or(StorageError::Corrupt)?[side];
                let mut halves = [None, None];
                halves[side] = Some((*child).rebase(&region, &half)?);
                (dimension, halves)
            }
            Node::RefPage { .. } => unreachable!("割る次元を割っている RefPage は直前で読み出した"),
            Node::Value(_) => unreachable!("Value は何も割らないので片側だけの編集になる"),
        };

        let regions = this.halves(dimension).ok_or(StorageError::Corrupt)?;
        let [mut lower, mut upper] = halves;
        let mut changed = false;
        for (half, region) in [&mut lower, &mut upper].into_iter().zip(&regions) {
            if let Some(sub) = target.intersection(region) {
                let (edited, did_change) =
                    Box::pin(self.edit_node(half.take(), region, &sub, op, pages)).await?;
                *half = edited;
                changed |= did_change;
            }
        }
        if changed
            && let (Some(l), Some(u)) = (&lower, &upper)
            && !l.split_dimensions().contains(dimension)
            && self.same_content(l, u, pages).await?
        {
            // ページへ書き出すバイトが少ないほう（RefPage として既にファイルにあるほう）を残す
            return Ok((if u.len() < l.len() { upper } else { lower }, true));
        }
        Ok((
            Node::join(this, dimension, [lower, upper], &regions)?,
            changed,
        ))
    }

    async fn edit_one_side(
        &mut self,
        node: Node,
        this: &FlexId,
        dimension: Dimension,
        target: &FlexId,
        op: &mut Op<'_, V>,
        pages: &mut HashMap<PageId, Node>,
    ) -> Result<(Option<Node>, bool), StorageError> {
        let regions = this.halves(dimension).ok_or(StorageError::Corrupt)?;
        let side = this.side_toward(dimension, target) as usize;
        let (edited, changed) =
            Box::pin(self.edit_node(Some(node.clone()), &regions[side], target, op, pages)).await?;
        if !changed {
            return Ok((Some(node), false));
        }
        let mut halves = [None, None];
        halves[side] = edited;
        halves[1 - side] = Some(self.share(node).await?);
        Ok((Node::join(this, dimension, halves, &regions)?, true))
    }

    async fn share(&mut self, node: Node) -> Result<Node, StorageError> {
        if 2 * node.len() <= NodePage::BODY_LEN {
            return Ok(node);
        }
        let (path, node) = match node {
            Node::Skip { path, child } => (Some(path), *child),
            node => (None, node),
        };
        let split_dimensions = node.split_dimensions();
        let ref_page = Node::RefPage {
            page_id: self.store(node).await?,
            split_dimensions,
        };
        Ok(match path {
            Some(path) => Node::Skip {
                path,
                child: Box::new(ref_page),
            },
            None => ref_page,
        })
    }

    /// `a` と `b` が、[`Node::RefPage`] の先まで含めて同じ中身か。ページは違いが見つかるまでの分だけ読む。
    async fn same_content(
        &self,
        a: &Node,
        b: &Node,
        pages: &mut HashMap<PageId, Node>,
    ) -> Result<bool, StorageError> {
        if a.split_dimensions() != b.split_dimensions() {
            return Ok(false);
        }
        Ok(match (a, b) {
            (Node::RefPage { page_id: p, .. }, Node::RefPage { page_id: q, .. }) if p == q => true,
            (Node::RefPage { page_id, .. }, other) | (other, Node::RefPage { page_id, .. }) => {
                let loaded = self.load(*page_id, pages).await?;
                Box::pin(self.same_content(&loaded, other, pages)).await?
            }
            (Node::Value(a), Node::Value(b)) => a == b,
            (
                Node::Branch {
                    dimension: da,
                    lower: la,
                    upper: ua,
                    ..
                },
                Node::Branch {
                    dimension: db,
                    lower: lb,
                    upper: ub,
                    ..
                },
            ) => {
                da == db
                    && Box::pin(self.same_content(la, lb, pages)).await?
                    && Box::pin(self.same_content(ua, ub, pages)).await?
            }
            (
                Node::Skip {
                    path: pa,
                    child: ca,
                },
                Node::Skip {
                    path: pb,
                    child: cb,
                },
            ) => pa == pb && Box::pin(self.same_content(ca, cb, pages)).await?,
            _ => false,
        })
    }

    /// ページ `page_id` の Node。`pages` に読んであればファイルを読まない。
    async fn load(
        &self,
        page_id: PageId,
        pages: &mut HashMap<PageId, Node>,
    ) -> Result<Node, StorageError> {
        if let Some(node) = pages.get(&page_id) {
            return Ok(node.clone());
        }
        let node = self.read_page(page_id).await?;
        pages.insert(page_id, node.clone());
        Ok(node)
    }
}

impl Node {
    pub(super) fn join(
        this: &FlexId,
        dimension: Dimension,
        [lower, upper]: [Option<Node>; 2],
        [lower_region, upper_region]: &[FlexId; 2],
    ) -> Result<Option<Node>, StorageError> {
        Ok(match (lower, upper) {
            (None, None) => None,
            (Some(lower), None) => Some(lower.rebase(lower_region, this)?),
            (None, Some(upper)) => Some(upper.rebase(upper_region, this)?),
            (Some(lower), Some(upper)) => Some(Node::Branch {
                dimension,
                split_dimensions: DimensionSet::from(dimension)
                    | lower.split_dimensions()
                    | upper.split_dimensions(),
                lower: Box::new(lower),
                upper: Box::new(upper),
            }),
        })
    }

    pub(super) fn rebase(self, from: &FlexId, to: &FlexId) -> Result<Node, StorageError> {
        if from == to {
            return Ok(self);
        }
        let (from, child) = match self {
            Node::Skip { path, child } => (
                path.to_absolute(from).map_err(|_| StorageError::Corrupt)?,
                child,
            ),
            node => (*from, Box::new(node)),
        };
        let path = from.relative_to(to).expect("from は to に含まれる");
        Ok(Node::Skip { path, child })
    }
}
