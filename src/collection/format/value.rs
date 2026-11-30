use crate::StorageError;
use alloc::{string::String, vec::Vec};

/// [`SpatialIdMap`](crate::collection::disk::SpatialIdMap) に格納できる値。値とバイト列を相互に変換する。
pub trait DiskValue: Clone {
    /// ファイルに記録し、別の型で開こうとしたときに見つけるための名前。型ごとに一意にし、後から変えないこと。
    /// 255 バイトを超える名前のファイルは作れない。
    ///
    /// ほかの言語からも読めるよう、組み込みの型は言語に依存しない名前を返す。
    ///
    /// | Rust の型 | 名前 | バイト列 |
    /// |---|---|---|
    /// | `()` | `unit` | 空 |
    /// | `bool` | `bool` | 1 バイト。`0` か `1` |
    /// | `u8`〜`u128`、`i8`〜`i128` | Rust の型と同じ | ビッグエンディアン。符号付きは 2 の補数 |
    /// | `[u8; N]` | `bytes[N]` | そのまま |
    /// | `Vec<u8>` | `bytes` | そのまま |
    /// | `String` | `string` | UTF-8 |
    ///
    /// 独自の型は、組み込みの名前とぶつからないよう `myapp.Risk` のように `.` で区切った名前空間を付ける。
    fn type_name() -> String;

    /// 自身のバイト列を返す。
    /// バイト列は [`SpatialIdMap::MAX_VALUE_LEN`](crate::collection::disk::SpatialIdMap::MAX_VALUE_LEN) バイト以下にすること。
    /// 超える値は書き込むときに [`StorageError::ValueTooLarge`] になる。
    fn encode(&self) -> impl AsRef<[u8]>;

    /// [`encode`](Self::encode) の逆。値として不正なバイト列なら [`StorageError::Corrupt`] を返す。
    fn decode(bytes: &[u8]) -> Result<Self, StorageError>;
}

impl DiskValue for () {
    fn type_name() -> String {
        "unit".into()
    }

    fn encode(&self) -> impl AsRef<[u8]> {
        []
    }

    fn decode(bytes: &[u8]) -> Result<Self, StorageError> {
        if bytes.is_empty() {
            Ok(())
        } else {
            Err(StorageError::Corrupt)
        }
    }
}

macro_rules! impl_disk_value_for_int {
    ($($int:ty),*) => {$(
        impl DiskValue for $int {
            fn type_name() -> String {
                stringify!($int).into()
            }

            fn encode(&self) -> impl AsRef<[u8]> {
                self.to_be_bytes()
            }

            fn decode(bytes: &[u8]) -> Result<Self, StorageError> {
                bytes
                    .try_into()
                    .map(<$int>::from_be_bytes)
                    .map_err(|_| StorageError::Corrupt)
            }
        }
    )*};
}

impl_disk_value_for_int!(u8, u16, u32, u64, u128, i8, i16, i32, i64, i128);

impl DiskValue for bool {
    fn type_name() -> String {
        "bool".into()
    }

    fn encode(&self) -> impl AsRef<[u8]> {
        [u8::from(*self)]
    }

    fn decode(bytes: &[u8]) -> Result<Self, StorageError> {
        match bytes {
            [0] => Ok(false),
            [1] => Ok(true),
            _ => Err(StorageError::Corrupt),
        }
    }
}

impl<const N: usize> DiskValue for [u8; N] {
    fn type_name() -> String {
        format!("bytes[{N}]")
    }

    fn encode(&self) -> impl AsRef<[u8]> {
        self
    }

    fn decode(bytes: &[u8]) -> Result<Self, StorageError> {
        bytes.try_into().map_err(|_| StorageError::Corrupt)
    }
}

impl DiskValue for Vec<u8> {
    fn type_name() -> String {
        "bytes".into()
    }

    fn encode(&self) -> impl AsRef<[u8]> {
        self
    }

    fn decode(bytes: &[u8]) -> Result<Self, StorageError> {
        Ok(bytes.to_vec())
    }
}

impl DiskValue for String {
    fn type_name() -> String {
        "string".into()
    }

    fn encode(&self) -> impl AsRef<[u8]> {
        self.as_bytes()
    }

    fn decode(bytes: &[u8]) -> Result<Self, StorageError> {
        String::from_utf8(bytes.to_vec()).map_err(|_| StorageError::Corrupt)
    }
}
