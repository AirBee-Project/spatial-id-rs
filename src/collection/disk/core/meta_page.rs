use crate::StorageError;
use crate::collection::disk::{DiskValue, page::Page, page::PageId};
use alloc::boxed::Box;
use zerocopy::byteorder::{BigEndian, U32, U64};
use zerocopy::{FromBytes, Immutable, IntoBytes, KnownLayout};

/// コミットのたびに書く、ルートの位置を残すページ。
/// ファイル先頭の 2 ページに世代の偶奇で交互に書く。書いている途中で落ちてもチェックサムが合わなくなるだけで、
/// もう一方に直前のコミットが残る。
#[derive(Clone, FromBytes, IntoBytes, Immutable, KnownLayout)]
#[repr(C)]
pub(super) struct MetaPage {
    generation: U64<BigEndian>,
    /// [`FlexId::ROOTS`](crate::FlexId::ROOTS) の各領域のルートのページ番号。0 はメタページの位置でルートには使われないので、ルートがないことを表す。
    roots: [U64<BigEndian>; 2],
    /// 値の型名
    value_type: U32<BigEndian>,
}

impl MetaPage {
    /// メタページを置く 2 ページ。
    pub(super) const PAGE_IDS: [PageId; 2] = [PageId(0), PageId(1)];

    pub(super) fn new(generation: u64, roots: [Option<PageId>; 2], value_type: u32) -> Self {
        MetaPage {
            generation: U64::new(generation),
            roots: roots.map(|root| U64::new(root.map_or(0, |page_id| page_id.0))),
            value_type: U32::new(value_type),
        }
    }

    /// 値の型 `V` を見分けるための値。[`DiskValue::type_name`] のチェックサム。
    pub(super) fn value_type<V: DiskValue>() -> u32 {
        crc32c::crc32c(V::type_name().as_bytes())
    }

    /// 読み出したメタページ `pages` のうち、チェックサムが合い世代が最も大きいもの。
    ///
    /// どれもチェックサムが合わなければ [`None`]。値の型が `value_type` と違えば [`StorageError::Incompatible`] を返す。
    pub(super) fn latest(
        pages: &[Box<Page>],
        value_type: u32,
    ) -> Result<Option<&Self>, StorageError> {
        let latest = pages
            .iter()
            .filter_map(|page| page.try_head_as::<Self>().ok())
            .max_by_key(|meta| meta.generation());
        match latest {
            Some(meta) if meta.value_type.get() != value_type => Err(StorageError::Incompatible),
            latest => Ok(latest),
        }
    }

    pub(super) fn generation(&self) -> u64 {
        self.generation.get()
    }

    /// 書き込む先のページと、書き込むページ。世代の偶奇で 2 つのメタページを交互に使う。
    pub(super) fn encode(&self) -> (PageId, Box<Page>) {
        let page_id = Self::PAGE_IDS[(self.generation() % 2) as usize];
        (page_id, Page::of(self))
    }

    /// 各領域のルートのページ。ルートがなければ [`None`]。メタページを指していれば [`StorageError::Corrupt`] を返す。
    pub(super) fn roots(&self) -> Result<[Option<PageId>; 2], StorageError> {
        let [upper, lower] = self.roots.map(|root| match PageId(root.get()) {
            PageId(0) => Ok(None),
            page_id => page_id.node_page().map(Some),
        });
        Ok([upper?, lower?])
    }
}

impl PageId {
    /// Node を置けるページなら自身を返す。メタページなら [`StorageError::Corrupt`] を返す。
    pub(super) fn node_page(self) -> Result<Self, StorageError> {
        if MetaPage::PAGE_IDS.contains(&self) {
            Err(StorageError::Corrupt)
        } else {
            Ok(self)
        }
    }
}
