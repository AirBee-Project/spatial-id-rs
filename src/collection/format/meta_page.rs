use super::{Page, PageId};
use crate::StorageError;
use alloc::boxed::Box;
use zerocopy::byteorder::{BigEndian, U16, U64};
use zerocopy::{FromBytes, Immutable, IntoBytes, KnownLayout};

/// コミットのたびに書く、ルートの位置を残すページ。
/// ファイル先頭の 2 ページに世代の偶奇で交互に書く。書いている途中で落ちてもチェックサムが合わなくなるだけで、
/// もう一方に直前のコミットが残る。
#[derive(Clone, FromBytes, IntoBytes, Immutable, KnownLayout)]
#[repr(C)]
pub(crate) struct MetaPage {
    /// disk 形式のファイルであることを示す [`MAGIC`](Self::MAGIC)。
    magic: [u8; 4],
    /// ファイル形式の [`VERSION`](Self::VERSION)。
    version: U16<BigEndian>,
    generation: U64<BigEndian>,
    /// [`FlexId::ROOTS`](crate::FlexId::ROOTS) の各領域のルートのページ番号。0 はメタページの位置でルートには使われないので、ルートがないことを表す。
    roots: [U64<BigEndian>; 2],
    /// [`value_type`](Self::value_type) のバイト長。
    value_type_len: u8,
    /// [`DiskValue::type_name`] の UTF-8。`value_type_len` バイトより後ろは 0 で埋める。
    value_type: [u8; 255],
}

impl MetaPage {
    /// メタページを置く 2 ページ。
    pub(crate) const PAGE_IDS: [PageId; 2] = [PageId(0), PageId(1)];

    const MAGIC: [u8; 4] = *b"SPID";

    /// 形式を変えたら上げる。違うバージョンのファイルは開かない。
    const VERSION: u16 = 1;

    /// 値の型の名前 `value_type` が 255 バイトを超えると [`StorageError::Incompatible`] を返す。
    pub(crate) fn new(
        generation: u64,
        roots: [Option<PageId>; 2],
        value_type: &str,
    ) -> Result<Self, StorageError> {
        let name = value_type.as_bytes();
        let value_type_len = u8::try_from(name.len()).map_err(|_| StorageError::Incompatible)?;
        let mut padded = [0; 255];
        padded[..name.len()].copy_from_slice(name);
        Ok(MetaPage {
            magic: Self::MAGIC,
            version: U16::new(Self::VERSION),
            generation: U64::new(generation),
            roots: roots.map(|root| U64::new(root.map_or(0, |page_id| page_id.0))),
            value_type_len,
            value_type: padded,
        })
    }

    /// 読み出したメタページ `pages` のうち、チェックサムが合い世代が最も大きいもの。
    ///
    /// どれもチェックサムが合わなければ [`None`]。disk 形式のファイルでなければ [`StorageError::Corrupt`]、
    /// 形式のバージョンか値の型が `value_type` と違えば [`StorageError::Incompatible`] を返す。
    pub(crate) fn latest<'a>(
        pages: &'a [Box<Page>],
        value_type: &str,
    ) -> Result<Option<&'a Self>, StorageError> {
        let Some(latest) = pages
            .iter()
            .filter_map(|page| page.try_head_as::<Self>().ok())
            .max_by_key(|meta| meta.generation())
        else {
            return Ok(None);
        };
        if latest.magic != Self::MAGIC {
            return Err(StorageError::Corrupt);
        }
        if latest.version.get() != Self::VERSION || latest.value_type()? != value_type {
            return Err(StorageError::Incompatible);
        }
        Ok(Some(latest))
    }

    /// ファイルを作ったときの値の型の名前。
    pub(crate) fn value_type(&self) -> Result<&str, StorageError> {
        self.value_type
            .get(..usize::from(self.value_type_len))
            .and_then(|name| core::str::from_utf8(name).ok())
            .ok_or(StorageError::Corrupt)
    }

    pub(crate) fn generation(&self) -> u64 {
        self.generation.get()
    }

    /// 書き込む先のページと、書き込むページ。世代の偶奇で 2 つのメタページを交互に使う。
    pub(crate) fn encode(&self) -> (PageId, Box<Page>) {
        let page_id = Self::PAGE_IDS[(self.generation() % 2) as usize];
        (page_id, Page::of(self))
    }

    /// 各領域のルートのページ。ルートがなければ [`None`]。メタページを指していれば [`StorageError::Corrupt`] を返す。
    pub(crate) fn roots(&self) -> Result<[Option<PageId>; 2], StorageError> {
        let [upper, lower] = self.roots.map(|root| match PageId(root.get()) {
            PageId(0) => Ok(None),
            page_id => page_id.node_page().map(Some),
        });
        Ok([upper?, lower?])
    }
}

impl PageId {
    /// Node を置けるページなら自身を返す。メタページなら [`StorageError::Corrupt`] を返す。
    pub(crate) fn node_page(self) -> Result<Self, StorageError> {
        if MetaPage::PAGE_IDS.contains(&self) {
            Err(StorageError::Corrupt)
        } else {
            Ok(self)
        }
    }
}
