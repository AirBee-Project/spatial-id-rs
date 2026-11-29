mod branch;
mod ref_page;
mod skip;
mod value;

pub(crate) use self::value::EncodedValue;
use self::{branch::RawBranch, ref_page::RawRefPage, skip::RawLongSkip, skip::RawShortSkip};
use crate::collection::disk::page::PageId;
use crate::id::dimension::{Dimension, DimensionSet};
use crate::id::relative_flex_id::{RelativeFlexId, ShortRelativeFlexId};
use crate::{FlexId, StorageError};
use alloc::boxed::Box;
use zerocopy::{IntoBytes, TryFromBytes};

/// 子の Node の種類。3bit で、あと 3 種類まで増やせる。
#[derive(Debug, Clone, Copy, PartialEq, Eq, TryFromBytes)]
#[repr(u8)]
pub(super) enum NodeKind {
    Value = 0,
    Branch = 1,
    ShortSkip = 2,
    RefPage = 3,
    LongSkip = 4,
}

impl TryFrom<u8> for NodeKind {
    type Error = StorageError;
    fn try_from(code: u8) -> Result<Self, Self::Error> {
        zerocopy::try_transmute!(code).map_err(|_| StorageError::Corrupt)
    }
}

/// ページから読み出した Node。親から渡される領域との相対位置で意味を持つ。
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Node {
    Value(EncodedValue),
    Branch {
        dimension: Dimension,
        /// 自身と子孫が割っている次元の集合。
        split_dimensions: DimensionSet,
        lower: Box<Node>,
        upper: Box<Node>,
    },
    /// 行き先 `path` の先だけに `child` がある。`child` は Skip ではない。
    Skip {
        path: RelativeFlexId,
        child: Box<Node>,
    },
    /// 別のページの Node。辿り着くまで読まない。
    RefPage {
        page_id: PageId,
        split_dimensions: DimensionSet,
    },
}

impl Node {
    /// 種類 `kind` の Node のバイト列 `bytes` を読み出す。
    pub(super) fn decode(kind: NodeKind, bytes: &[u8]) -> Result<Self, StorageError> {
        match kind {
            NodeKind::Value => Node::decode_value(bytes),
            NodeKind::Branch => Node::decode_branch(bytes),
            NodeKind::ShortSkip => Node::decode_short_skip(bytes),
            NodeKind::LongSkip => Node::decode_long_skip(bytes),
            NodeKind::RefPage => Node::decode_ref_page(bytes),
        }
    }

    /// 領域 `this` の自身の子と、子が受け持つ領域。Value と RefPage は子を持たない。
    pub(super) fn children(
        &self,
        this: &FlexId,
    ) -> Result<impl Iterator<Item = (&Node, FlexId)>, StorageError> {
        let children = match self {
            Node::Branch {
                dimension,
                lower,
                upper,
                ..
            } => {
                let [lower_region, upper_region] =
                    this.halves(*dimension).ok_or(StorageError::Corrupt)?;
                [
                    Some((&**lower, lower_region)),
                    Some((&**upper, upper_region)),
                ]
            }
            Node::Skip { path, child } => {
                let region = path.to_absolute(this).map_err(|_| StorageError::Corrupt)?;
                [Some((&**child, region)), None]
            }
            Node::Value(_) | Node::RefPage { .. } => [None, None],
        };
        Ok(children.into_iter().flatten())
    }

    /// [`write`](Self::write) したときの種類。
    pub(super) fn kind(&self) -> NodeKind {
        match self {
            Node::Value(_) => NodeKind::Value,
            Node::Branch { .. } => NodeKind::Branch,
            Node::Skip { path, .. } => match ShortRelativeFlexId::new(*path) {
                Some(_) => NodeKind::ShortSkip,
                None => NodeKind::LongSkip,
            },
            Node::RefPage { .. } => NodeKind::RefPage,
        }
    }

    /// [`write`](Self::write) したときのバイト長。
    pub(super) fn len(&self) -> usize {
        self.header_len()
            + match self {
                Node::Branch { lower, upper, .. } => lower.len() + upper.len(),
                Node::Skip { child, .. } => child.len(),
                Node::Value(_) | Node::RefPage { .. } => 0,
            }
    }

    /// [`write`](Self::write) したときの、子を除いたバイト長。
    pub(super) fn header_len(&self) -> usize {
        match (self.kind(), self) {
            (_, Node::Value(value)) => value.as_bytes().len(),
            (NodeKind::Branch, _) => size_of::<RawBranch>(),
            (NodeKind::ShortSkip, _) => size_of::<RawShortSkip>(),
            (NodeKind::LongSkip, _) => size_of::<RawLongSkip>(),
            (NodeKind::RefPage, _) => size_of::<RawRefPage>(),
            (NodeKind::Value, _) => unreachable!("Value の種類は Value の Node だけ"),
        }
    }

    pub(super) fn split_dimensions(&self) -> DimensionSet {
        match self {
            Node::Value(_) => DimensionSet::EMPTY,
            Node::Branch {
                split_dimensions, ..
            }
            | Node::RefPage {
                split_dimensions, ..
            } => *split_dimensions,
            Node::Skip { path, child } => path.deeper_dimensions() | child.split_dimensions(),
        }
    }

    /// 自身のバイト列を `dst` の先頭から書き、残りのスライスを返す。
    pub(super) fn write<'a>(&self, dst: &'a mut [u8]) -> &'a mut [u8] {
        fn put<'a>(dst: &'a mut [u8], src: &[u8]) -> &'a mut [u8] {
            let (head, rest) = dst.split_at_mut(src.len());
            head.copy_from_slice(src);
            rest
        }
        match self {
            Node::Value(value) => put(dst, value.as_bytes()),
            Node::Branch {
                dimension,
                split_dimensions,
                lower,
                upper,
            } => {
                // 見出しに入れる lower の長さは、lower を書いて減った分で求める。
                // len() で求めると子孫の Branch ごとに部分木をたどり直し、深い木で書き出しが遅くなる
                let (header, body) = dst.split_at_mut(size_of::<RawBranch>());
                let body_len = body.len();
                let rest = lower.write(body);
                let header_bytes = RawBranch::new(
                    *dimension,
                    *split_dimensions,
                    lower.kind(),
                    upper.kind(),
                    body_len - rest.len(),
                );
                header.copy_from_slice(header_bytes.as_bytes());
                upper.write(rest)
            }
            Node::Skip { path, child } => {
                let dst = match ShortRelativeFlexId::new(*path) {
                    Some(short) => put(dst, RawShortSkip::new(short, child.kind()).as_bytes()),
                    None => put(dst, RawLongSkip::new(path, child.kind()).as_bytes()),
                };
                child.write(dst)
            }
            Node::RefPage {
                page_id,
                split_dimensions,
            } => put(dst, RawRefPage::new(*page_id, *split_dimensions).as_bytes()),
        }
    }
}
