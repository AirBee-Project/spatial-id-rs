//! ファイルの木に、メモリ上の木を重ねる。

use crate::collection::format::{Node, PageId};
use crate::id::dimension::{Dimension, DimensionSet};
use crate::{FlexId, StorageError};
use alloc::boxed::Box;

/// ファイルの木に、メモリ上の木（[`Node::RefPage`] を含まない）を重ねる。ページは `load` で読む。
pub(super) struct Overlay<L> {
    load: L,
}

impl<L, F> Overlay<L>
where
    L: FnMut(PageId) -> F,
    F: Future<Output = Result<Node, StorageError>>,
{
    pub(super) fn new(load: L) -> Self {
        Overlay { load }
    }

    /// ルートが `base` のファイルの木に、ルートが `top` の木を重ねたルート。どちらも [`FlexId::ROOTS`] の順。
    pub(super) async fn roots(
        &mut self,
        base: [Option<PageId>; 2],
        top: [Option<Node>; 2],
    ) -> Result<[Option<Node>; 2], StorageError> {
        let mut roots = [None, None];
        for (((root, base), top), region) in roots.iter_mut().zip(base).zip(top).zip(&FlexId::ROOTS)
        {
            let base = match base {
                Some(page_id) => Some((self.load)(page_id).await?),
                None => None,
            };
            *root = self.apply(region, base, top).await?;
        }
        Ok(roots)
    }

    /// 領域 `this` の `base` に `top` を重ねた Node。`top` に値がある場所は `top` の値、ほかは `base` の値になる。
    ///
    /// 結果の形は、メモリ上の木で同じ値を書き込んだときと同じになるよう、同じ規則で割ってまとめる。
    async fn apply(
        &mut self,
        this: &FlexId,
        base: Option<Node>,
        top: Option<Node>,
    ) -> Result<Option<Node>, StorageError> {
        let (base, top) = match (base, top) {
            (base, None) => return Ok(base),
            (None, top) | (_, top @ Some(Node::Value(_))) => return Ok(top),
            (Some(Node::RefPage { page_id, .. }), Some(top)) => ((self.load)(page_id).await?, top),
            (Some(base), Some(top)) => (base, top),
        };
        // 結果も粗い次元から割るよう、両方の最初の次元のうち粗い方で割る
        let dimension = this
            .coarsest_dimension_in(base.head_dimensions() | top.head_dimensions())
            .ok_or(StorageError::Corrupt)?;
        let halves = this.halves(dimension).ok_or(StorageError::Corrupt)?;
        let [base_lower, base_upper] = base.split(this, dimension, &halves)?;
        let [top_lower, top_upper] = top.split(this, dimension, &halves)?;
        let lower = Box::pin(self.apply(&halves[0], base_lower, top_lower)).await?;
        let upper = Box::pin(self.apply(&halves[1], base_upper, top_upper)).await?;
        if let (Some(l), Some(u)) = (&lower, &upper)
            && !l.split_dimensions().contains(dimension)
            && self.same_content(l, u).await?
        {
            // ファイルに既にあるほう（RefPage）を残せば、書き直すページが減る
            return Ok(if matches!(u, Node::RefPage { .. }) {
                upper
            } else {
                lower
            });
        }
        Node::join(this, dimension, [lower, upper], &halves)
    }

    /// `a` と `b` が、[`Node::RefPage`] の先まで含めて同じ中身か。ページは違いが見つかるまでの分だけ読む。
    async fn same_content(&mut self, a: &Node, b: &Node) -> Result<bool, StorageError> {
        if a.split_dimensions() != b.split_dimensions() {
            return Ok(false);
        }
        Ok(match (a, b) {
            (Node::RefPage { page_id: p, .. }, Node::RefPage { page_id: q, .. }) if p == q => true,
            (Node::RefPage { page_id, .. }, other) | (other, Node::RefPage { page_id, .. }) => {
                let loaded = (self.load)(*page_id).await?;
                Box::pin(self.same_content(&loaded, other)).await?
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
                    && Box::pin(self.same_content(la, lb)).await?
                    && Box::pin(self.same_content(ua, ub)).await?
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
            ) => pa == pb && Box::pin(self.same_content(ca, cb)).await?,
            _ => false,
        })
    }
}

impl Node {
    /// 最初に割る次元の候補。
    fn head_dimensions(&self) -> DimensionSet {
        match self {
            Node::Value(_) => DimensionSet::EMPTY,
            Node::Branch { dimension, .. } => (*dimension).into(),
            node => node.split_dimensions(),
        }
    }

    /// 領域 `this` のこの Node を `dimension` で割った `[下, 上]`。`dimension` で割っていなければ、両側に同じ Node を返す。
    ///
    /// `halves` は `this` を `dimension` で割った `[下, 上]` の領域。
    fn split(
        self,
        this: &FlexId,
        dimension: Dimension,
        halves: &[FlexId; 2],
    ) -> Result<[Option<Node>; 2], StorageError> {
        let (path, child) = match self {
            Node::Branch {
                dimension: d,
                lower,
                upper,
                ..
            } if d == dimension => return Ok([Some(*lower), Some(*upper)]),
            Node::Skip { path, child } => (path, child),
            node => return Ok([Some(node.clone()), Some(node)]),
        };
        let region = path.to_absolute(this).map_err(|_| StorageError::Corrupt)?;
        if region.finer_dimensions_than(this).contains(dimension) {
            let side = this.side_toward(dimension, &region) as usize;
            let mut split = [None, None];
            split[side] = Some(child.rebase(&region, &halves[side])?);
            return Ok(split);
        }
        // その次元では中身が変わらないので、下も上も同じ中身になる。行き先はそれぞれの半分に切り詰める
        let [lower, upper] = halves;
        let narrowed = |half: &FlexId| region.intersection(half).ok_or(StorageError::Corrupt);
        Ok([
            Some((*child).clone().rebase(&narrowed(lower)?, lower)?),
            Some(child.rebase(&narrowed(upper)?, upper)?),
        ])
    }
}
