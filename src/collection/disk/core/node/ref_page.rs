use super::Node;
use crate::StorageError;
use crate::collection::disk::page::PageId;
use crate::id::dimension::DimensionSet;
use zerocopy::{FromBytes, Immutable, IntoBytes, KnownLayout, Unaligned};

/// 下位 40bit に詰めた PageId。
#[derive(Clone, Copy, FromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
#[repr(transparent)]
pub(super) struct PageId40([u8; 5]);

impl From<PageId> for PageId40 {
    fn from(page_id: PageId) -> Self {
        let [_, _, _, bytes @ ..] = page_id.0.to_be_bytes();
        PageId40(bytes)
    }
}

impl From<PageId40> for PageId {
    fn from(PageId40([a, b, c, d, e]): PageId40) -> Self {
        PageId(u64::from_be_bytes([0, 0, 0, a, b, c, d, e]))
    }
}

/// 別のページのルートを指す Node。
///
/// | bit   | 内容                                       |
/// |-------|--------------------------------------------|
/// | 47-44 | 0 （現状は空き）                           |
/// | 43-40 | 行き先のルートと子孫が割っている次元の集合 |
/// | 39-0  | 行き先の PageId                            |
#[derive(FromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
#[repr(C)]
pub(super) struct RawRefPage {
    head: u8,
    page_id: PageId40,
}

impl RawRefPage {
    pub(super) fn new(page_id: PageId, split_dimensions: DimensionSet) -> Self {
        RawRefPage {
            head: u8::from(split_dimensions),
            page_id: page_id.into(),
        }
    }

    pub(super) fn page_id(&self) -> PageId {
        self.page_id.into()
    }

    pub(super) fn split_dimensions(&self) -> DimensionSet {
        DimensionSet::from_bits(self.head & 0xF)
    }
}

impl Node {
    pub(super) fn decode_ref_page(bytes: &[u8]) -> Result<Self, StorageError> {
        let raw = RawRefPage::ref_from_bytes(bytes).map_err(|_| StorageError::Corrupt)?;
        Ok(Node::RefPage {
            page_id: raw.page_id().node_page()?,
            split_dimensions: raw.split_dimensions(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::NodeKind;
    use super::*;

    #[test]
    fn decode_rejects_ref_to_meta_page() {
        for (page_id, ok) in [(PageId(0), false), (PageId(1), false), (PageId(2), true)] {
            let bytes = RawRefPage::new(page_id, DimensionSet::EMPTY);
            assert_eq!(
                Node::decode(NodeKind::RefPage, bytes.as_bytes()).is_ok(),
                ok
            );
        }
    }
}
