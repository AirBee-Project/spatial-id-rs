use super::{Node, NodeKind};
use crate::StorageError;
use crate::id::relative_flex_id::{RelativeFlexId, ShortRelativeFlexId};
use alloc::boxed::Box;
use zerocopy::byteorder::{BigEndian, U16};
use zerocopy::{FromBytes, Immutable, IntoBytes, KnownLayout, Unaligned};

/// 行き先を [ShortRelativeFlexId] で表せる Skip の、子より前の部分。この後ろに子が続く。
///
/// | bit   | 内容                                   |
/// |-------|----------------------------------------|
/// | 23-8  | 行き先の [ShortRelativeFlexId]         |
/// | 7-3   | 0 （現状は空き）                       |
/// | 2-0   | 子の種類                               |
#[derive(FromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
#[repr(C)]
pub(super) struct RawShortSkip {
    path: U16<BigEndian>,
    child: u8,
}

impl RawShortSkip {
    pub(super) fn new(path: ShortRelativeFlexId, child_kind: NodeKind) -> Self {
        RawShortSkip {
            path: U16::new(u16::from(path)),
            child: child_kind as u8,
        }
    }

    pub(super) fn path(&self) -> Result<ShortRelativeFlexId, StorageError> {
        ShortRelativeFlexId::from_bits(self.path.get()).ok_or(StorageError::Corrupt)
    }

    pub(super) fn child_kind(&self) -> Result<NodeKind, StorageError> {
        NodeKind::try_from(self.child)
    }
}

/// 行き先を [ShortRelativeFlexId] で表せない Skip の、子より前の部分。この後ろに子が続く。
///
/// | bit     | 内容                                                     |
/// |---------|----------------------------------------------------------|
/// | 167-8   | 行き先の [RelativeFlexId]（[`RelativeFlexId::encode`]）  |
/// | 7-3     | 0 （現状は空き）                                         |
/// | 2-0     | 子の種類                                                 |
#[derive(FromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
#[repr(C)]
pub(super) struct RawLongSkip {
    path: [u8; RelativeFlexId::ENCODED_LEN],
    child: u8,
}

impl RawLongSkip {
    pub(super) fn new(path: &RelativeFlexId, child_kind: NodeKind) -> Self {
        RawLongSkip {
            path: path.encode(),
            child: child_kind as u8,
        }
    }

    pub(super) fn path(&self) -> Result<RelativeFlexId, StorageError> {
        RelativeFlexId::decode(&self.path).map_err(|_| StorageError::Corrupt)
    }

    pub(super) fn child_kind(&self) -> Result<NodeKind, StorageError> {
        NodeKind::try_from(self.child)
    }
}

impl Node {
    pub(super) fn decode_short_skip(bytes: &[u8]) -> Result<Self, StorageError> {
        let (header, child) =
            RawShortSkip::ref_from_prefix(bytes).map_err(|_| StorageError::Corrupt)?;
        Node::decode_skip(header.path()?.into(), header.child_kind()?, child)
    }

    pub(super) fn decode_long_skip(bytes: &[u8]) -> Result<Self, StorageError> {
        let (header, child) =
            RawLongSkip::ref_from_prefix(bytes).map_err(|_| StorageError::Corrupt)?;
        Node::decode_skip(header.path()?, header.child_kind()?, child)
    }

    fn decode_skip(
        path: RelativeFlexId,
        child_kind: NodeKind,
        child: &[u8],
    ) -> Result<Self, StorageError> {
        // 深さ 0 の Skip を許すと、RefPage が循環していても辿るたびに領域が狭まらず、最大ズームで止まらない
        if path.deeper_dimensions().is_empty()
            || matches!(child_kind, NodeKind::ShortSkip | NodeKind::LongSkip)
        {
            return Err(StorageError::Corrupt);
        }
        Ok(Node::Skip {
            path,
            child: Box::new(Node::decode(child_kind, child)?),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FlexId;

    #[test]
    fn decode_rejects_skip_without_descent() {
        let path = ShortRelativeFlexId::from_bits(0).unwrap();
        let bytes = RawShortSkip::new(path, NodeKind::Value);
        assert_eq!(
            Node::decode(NodeKind::ShortSkip, bytes.as_bytes()),
            Err(StorageError::Corrupt)
        );
    }

    #[test]
    fn decode_rejects_skip_into_skip() {
        let child = FlexId::new(1, 0, 0, 0, 0, 0).unwrap();
        let path = ShortRelativeFlexId::new(child.relative_to(&FlexId::ROOTS[0]).unwrap()).unwrap();
        let inner = RawShortSkip::new(path, NodeKind::Value);
        assert!(Node::decode(NodeKind::ShortSkip, inner.as_bytes()).is_ok());

        let mut bytes = RawShortSkip::new(path, NodeKind::ShortSkip)
            .as_bytes()
            .to_vec();
        bytes.extend_from_slice(inner.as_bytes());
        assert_eq!(
            Node::decode(NodeKind::ShortSkip, &bytes),
            Err(StorageError::Corrupt)
        );
    }

    #[test]
    fn long_skip_round_trips() {
        let child = FlexId::new(20, 5, 20, 7, 20, 9).unwrap();
        let path = child.relative_to(&FlexId::ROOTS[0]).unwrap();
        assert!(ShortRelativeFlexId::new(path).is_none());
        let skip = Node::Skip {
            path,
            child: Box::new(Node::Value(super::super::EncodedValue::from_bytes(&[4]))),
        };
        let mut bytes = vec![0; skip.len()];
        assert!(skip.write(&mut bytes).is_empty());
        assert_eq!(Node::decode(NodeKind::LongSkip, &bytes), Ok(skip));
    }
}
