//! 同じ空間に複数の値が重なったときに、1つにまとめる規則 [`MergePolicy`]。

mod average;
mod keep_existing;
mod max;
mod min;
mod overwrite;
mod saturating_add;
mod saturating_sub;
mod sum;

pub use average::Average;
pub use keep_existing::KeepExisting;
pub use max::Max;
pub use min::Min;
pub use overwrite::Overwrite;
pub use saturating_sub::SaturatingSub;
pub use sum::Sum;

// 外部から名前を参照できないので、MergePolicy と SaturatingAdd をこのクレートの型だけに限れる
pub(crate) mod sealed {
    pub trait Sealed {}

    /// 規則の名前。JSON にはこの名前で書き、読むときはこの名前から規則の型を選ぶ。
    pub trait Named: Sealed {
        const NAME: &'static str;
    }
}

macro_rules! impl_named {
    ($($t:ty => $name:literal),*) => {$(
        impl sealed::Sealed for $t {}
        impl sealed::Named for $t {
            const NAME: &'static str = $name;
        }
    )*};
}

impl_named!(
    Average => "average",
    KeepExisting => "keepExisting",
    Max => "max",
    Min => "min",
    Overwrite => "overwrite",
    SaturatingSub => "saturatingSub",
    Sum => "sum"
);

/// 同一の空間に複数の値が集まったときに、それらを1つの値に集約する規則。
///
/// 実装はこのモジュールの型に限り、外部の型には実装できない。
pub trait MergePolicy<V>: sealed::Named + Send + Sync + 'static {
    /// この集約規則が可換（`resolve(a, b) == resolve(b, a)`）であるかどうか
    const IS_COMMUTATIVE: bool;

    /// 衝突した2つの値を合成して返す
    fn resolve(a: V, b: V) -> V;

    /// 衝突した複数の値を一括で合成して返す。値が1つもなければ [`None`] を返す
    fn resolve_many(mut iter: impl Iterator<Item = V>) -> Option<V> {
        let first = iter.next()?;
        Some(iter.fold(first, Self::resolve))
    }
}
