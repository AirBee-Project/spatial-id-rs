use crate::error::StorageError;
use alloc::string::String;

/// disk 形式の SpatialIdMap と `QueryPlan` に入れられる値。値とバイト列を相互に変換する。
///
/// 次の表の組み込みの型だけが実装する。
pub trait DiskValue: Clone + sealed::Sealed {
    /// ファイルと `QueryPlan` の JSON に書き、別の型で開こうとしたときに見つけるための名前。
    ///
    /// ほかの言語からも読めるよう、言語に依存しない名前を返す。
    ///
    /// | 名前 | バイト列 | Rust の型 | TypeScript の型 |
    /// |---|---|---|---|
    /// | `empty` | 空 | `()` | `undefined` |
    /// | `boolean` | 1 バイト。`0` か `1` | `bool` | `boolean` |
    /// | `uint8`〜`uint64` | ビッグエンディアン | `u8`〜`u64` | `number` |
    /// | `int8`〜`int64` | ビッグエンディアン（2 の補数） | `i8`〜`i64` | `number` |
    /// | `string` | UTF-8 | `String` | `string` |
    fn type_name() -> String;

    /// 自身のバイト列を返す。
    /// disk の `SpatialIdMap::MAX_VALUE_LEN` バイトを超える値は、書き込むときに [`StorageError::ValueTooLarge`] になる。
    fn encode(&self) -> impl AsRef<[u8]>;

    /// [`encode`](Self::encode) の逆。値として不正なバイト列なら [`StorageError::Corrupt`] を返す。
    fn decode(bytes: &[u8]) -> Result<Self, StorageError>;
}

impl DiskValue for () {
    fn type_name() -> String {
        "empty".into()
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
    ($($int:ty => $name:literal),* $(,)?) => {$(
        impl DiskValue for $int {
            fn type_name() -> String {
                $name.into()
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

impl_disk_value_for_int!(
    u8 => "uint8",
    u16 => "uint16",
    u32 => "uint32",
    u64 => "uint64",
    i8 => "int8",
    i16 => "int16",
    i32 => "int32",
    i64 => "int64",
);

impl DiskValue for bool {
    fn type_name() -> String {
        "boolean".into()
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

mod sealed {
    // QueryPlan は値の型ごとに使える規則を選ぶので、unstable では選び方を持つトレイトで閉じる
    #[cfg(feature = "unstable")]
    pub use crate::query::plan::ops::sealed::Sealed;

    #[cfg(not(feature = "unstable"))]
    pub trait Sealed {}

    #[cfg(not(feature = "unstable"))]
    macro_rules! impl_sealed {
        ($($t:ty),*) => {$(impl Sealed for $t {})*};
    }
    #[cfg(not(feature = "unstable"))]
    impl_sealed!(
        (),
        bool,
        u8,
        u16,
        u32,
        u64,
        i8,
        i16,
        i32,
        i64,
        alloc::string::String
    );
}
