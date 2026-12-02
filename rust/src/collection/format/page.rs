use crate::error::StorageError;
use alloc::boxed::Box;
use zerocopy::{FromZeros, Immutable, IntoBytes, KnownLayout, TryFromBytes};

/// ファイル先頭からの 0 始まりのページ番号。
#[repr(transparent)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct PageId(pub(crate) u64);

#[repr(C, align(4096))]
#[derive(Clone, FromZeros)]
pub(crate) struct Page(pub(crate) [u8; Page::SIZE]);

const _: () = assert!(align_of::<Page>() == Page::SIZE);

impl Page {
    pub(crate) const SIZE: usize = 4096;

    /// 中身に使えるバイト長。末尾の 4 バイトは CRC32C チェックサム。
    pub(crate) const CAPACITY: usize = Self::SIZE - size_of::<u32>();

    pub(crate) fn new() -> Box<Self> {
        Self::new_box_zeroed().unwrap_or_else(|_| {
            alloc::alloc::handle_alloc_error(core::alloc::Layout::new::<Self>())
        })
    }

    /// 先頭に `bytes` を写したページ。`bytes` が 1 ページに満たなければ残りをゼロのまま残すので、
    /// チェックサムが合わずに [`StorageError::Corrupt`] になる。
    #[cfg(feature = "http")]
    pub(crate) fn from_bytes(bytes: &[u8]) -> Box<Self> {
        let mut page = Self::new();
        let len = bytes.len().min(Self::SIZE);
        page.0[..len].copy_from_slice(&bytes[..len]);
        page
    }

    /// 先頭に `value` を書き、残りをゼロ埋めし、末尾にチェックサムを付与したページを生成する。
    pub(crate) fn of<T: IntoBytes + Immutable>(value: &T) -> Box<Self> {
        const { assert!(size_of::<T>() <= Page::CAPACITY) };
        let bytes = value.as_bytes();
        let mut page = Self::new();
        page.0[..bytes.len()].copy_from_slice(bytes);
        let checksum = page.checksum();
        page.0[Self::CAPACITY..].copy_from_slice(&checksum.to_be_bytes());
        page
    }

    /// 先頭を `T` として読み取る。チェックサムが一致しないか、`T` として不正なビット列ならエラーを返す。
    pub(crate) fn try_head_as<T: TryFromBytes + KnownLayout + Immutable>(
        &self,
    ) -> Result<&T, StorageError> {
        const { assert!(size_of::<T>() <= Page::CAPACITY) };

        if self.0[Self::CAPACITY..] != self.checksum().to_be_bytes() {
            return Err(StorageError::Corrupt);
        }
        T::try_ref_from_prefix(&self.0[..Self::CAPACITY])
            .map(|(head, _)| head)
            .map_err(|_| StorageError::Corrupt)
    }

    /// 全てのバイトが 0 かどうか。
    pub(crate) fn is_zeroed(&self) -> bool {
        self.0.iter().all(|&byte| byte == 0)
    }

    /// `id` が示すページのファイル上の位置。
    pub(crate) fn offset(id: PageId) -> u64 {
        id.0 * Page::SIZE as u64
    }

    fn checksum(&self) -> u32 {
        crc32c::crc32c(&self.0[..Self::CAPACITY])
    }
}
