use super::{Node, NodeKind};
use crate::StorageError;
use crate::id::dimension::{Dimension, DimensionSet};
use alloc::boxed::Box;
use zerocopy::{FromBytes, Immutable, IntoBytes, KnownLayout, Unaligned};

/// Branch の子より前の部分。この後ろに lower、upper が続く。
///
/// | bit   | 内容                                   |
/// |-------|----------------------------------------|
/// | 23-22 | 割る次元                               |
/// | 21-18 | 自身と子孫が割っている次元の集合       |
/// | 17-15 | lower の子の種類                       |
/// | 14-12 | upper の子の種類                       |
/// | 11-0  | lower の子のバイト長                   |
#[derive(FromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
#[repr(transparent)]
pub(super) struct RawBranch([u8; 3]);

impl RawBranch {
    /// lower のバイト長に使うビット数。lower を読まずに upper の位置を求めるために持つ。
    const LOWER_LEN_BITS: u32 = 12;

    pub(super) fn new(
        dimension: Dimension,
        split_dimensions: DimensionSet,
        lower_kind: NodeKind,
        upper_kind: NodeKind,
        lower_len: usize,
    ) -> Self {
        assert!(lower_len < 1 << Self::LOWER_LEN_BITS);
        let bits = (dimension as u32) << 22
            | u32::from(u8::from(split_dimensions)) << 18
            | (lower_kind as u32) << 15
            | (upper_kind as u32) << 12
            | lower_len as u32;
        let [_, bytes @ ..] = bits.to_be_bytes();
        RawBranch(bytes)
    }

    fn bits(&self) -> u32 {
        let [a, b, c] = self.0;
        u32::from_be_bytes([0, a, b, c])
    }

    pub(super) fn dimension(&self) -> Dimension {
        Dimension::ALL[(self.bits() >> 22) as usize]
    }

    pub(super) fn split_dimensions(&self) -> DimensionSet {
        DimensionSet::from_bits((self.bits() >> 18) as u8 & 0xF)
    }

    pub(super) fn lower_kind(&self) -> Result<NodeKind, StorageError> {
        NodeKind::try_from((self.bits() >> 15) as u8 & 0b111)
    }

    pub(super) fn upper_kind(&self) -> Result<NodeKind, StorageError> {
        NodeKind::try_from((self.bits() >> 12) as u8 & 0b111)
    }

    pub(super) fn lower_len(&self) -> usize {
        (self.bits() & ((1 << Self::LOWER_LEN_BITS) - 1)) as usize
    }
}

impl Node {
    pub(super) fn decode_branch(bytes: &[u8]) -> Result<Self, StorageError> {
        let (header, rest) =
            RawBranch::ref_from_prefix(bytes).map_err(|_| StorageError::Corrupt)?;
        let (lower, upper) = rest
            .split_at_checked(header.lower_len())
            .ok_or(StorageError::Corrupt)?;
        Ok(Node::Branch {
            dimension: header.dimension(),
            split_dimensions: header.split_dimensions(),
            lower: Box::new(Node::decode(header.lower_kind()?, lower)?),
            upper: Box::new(Node::decode(header.upper_kind()?, upper)?),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::EncodedValue;
    use super::*;

    #[test]
    fn branch_round_trips() {
        let branch = Node::Branch {
            dimension: Dimension::X,
            split_dimensions: DimensionSet::from(Dimension::X),
            lower: Box::new(Node::Value(EncodedValue::from_bytes(&[1, 2]))),
            upper: Box::new(Node::Value(EncodedValue::from_bytes(&[3]))),
        };
        let mut bytes = vec![0; branch.len()];
        assert!(branch.write(&mut bytes).is_empty());
        assert_eq!(Node::decode(NodeKind::Branch, &bytes), Ok(branch));
    }

    #[test]
    fn decode_rejects_lower_longer_than_rest() {
        let header = RawBranch::new(
            Dimension::X,
            DimensionSet::from(Dimension::X),
            NodeKind::Value,
            NodeKind::Value,
            2,
        );
        assert_eq!(
            Node::decode(NodeKind::Branch, header.as_bytes()),
            Err(StorageError::Corrupt)
        );
    }
}
