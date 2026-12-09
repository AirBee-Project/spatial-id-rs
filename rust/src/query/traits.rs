use crate::query::Query;
use crate::query::cancellation::CancellationToken;
#[cfg(feature = "unstable")]
use crate::query::plan::Location;
use crate::query::query_iter::{QueryIter, QueryStream};
use crate::{Error, RangeId};
use alloc::vec::Vec;

/// [`Query`] が扱える値。条件を満たす型には自動で実装される。
pub trait SafeValue: PartialEq + Clone + Send + Sync {}

impl<T: PartialEq + Clone + Send + Sync> SafeValue for T {}

/// クエリのデータを提供するTrait。[`SpatialIdMap`](crate::SpatialIdMap) やリモートのデータベースなどに実装する。
///
/// # 実装の仕方
///
/// 同期でも読めるなら [`Mode`](Self::Mode) を [`ReadSync`] にして [`SyncSource`] も実装する。
/// ネットワーク越しに読むなど、非同期でしか読めないなら [`ReadAsync`] にする。
/// [`ReadAsync`] の入力源を含む [`Query`] は、[`QueryOutput`](crate::query::QueryOutput) を [`Stream`](futures_util::Stream) として読む方法でしか評価できない。
///
/// 返す列は [`QueryIter`] の制約を満たす。
/// [`QueryIter`] を作る `QueryIter::from_ordered` は `unstable` feature でだけ公開されるので、
/// クレートの外で実装するにはこの feature が要る。
///
/// - FlexId の Z-order 列で読み出せるなら、`QueryIter::from_ordered` で包んで逐次に流す。
///   `FlexId::zorder_key` の昇順で保存したデータベースを、その順に一度だけ走査し、
///   `targets` のどれかと [`intersects_range`](crate::FlexId::intersects_range) する要素を返す場合がこれにあたる。
///   `targets` ごとに分けて読むと、複数の `targets` と重なる要素が重複し、順序も崩れうるので、
///   全ての `targets` をまとめて一度に読む。
pub trait Source: Send + Sync {
    type Value: SafeValue;

    /// 同期で読めるなら [`ReadSync`]、非同期でしか読めないなら [`ReadAsync`]。
    type Mode: ReadMode;

    /// `targets` のどれかと重なる要素を、それぞれ1回ずつ、[`QueryIter`] の制約を満たす順に非同期に返す。
    ///
    /// `targets` は互いに重なっていてもよく、順序も問わない。
    /// 返す要素は `targets` の外にはみ出していてもよい。
    fn read_async<'a>(
        &'a self,
        targets: &'a [RangeId],
        token: &'a CancellationToken,
    ) -> QueryStream<'a, Self::Value>;

    /// `QueryPlan` の JSON に既定の場所として書く、この入力源のファイルや URL。
    /// 場所を持たない入力源は [`None`] を返す。
    #[cfg(feature = "unstable")]
    fn location(&self) -> Option<Location> {
        None
    }

    fn query(self) -> Query<Self::Value, Self::Mode>
    where
        Self: Sized + 'static + Into<Query<Self::Value, Self::Mode>>,
    {
        self.into()
    }
}

/// 同期でも読める [`Source`]。
pub trait SyncSource: Source<Mode = ReadSync> {
    /// [`read_async`](Source::read_async) と同じ要素を、[`QueryIter`] で同期に返す。
    fn read<'a>(
        &'a self,
        targets: &[RangeId],
        token: &CancellationToken,
    ) -> Result<QueryIter<'a, Self::Value>, Error>;
}

/// [`Query`] を同期で評価できるかを表す型。[`ReadSync`] と [`ReadAsync`] だけが実装する。
pub trait ReadMode: sealed::Sealed + Send + Sync + 'static {
    /// この読み方と `M` の入力源を組み合わせた [`Query`] の読み方。どちらかが [`ReadAsync`] なら [`ReadAsync`]。
    type Join<M: ReadMode>: ReadMode;
}

/// 同期でも非同期でも評価できる。
pub enum ReadSync {}

/// 非同期でしか評価できない。
pub enum ReadAsync {}

impl ReadMode for ReadSync {
    type Join<M: ReadMode> = M;
}

impl ReadMode for ReadAsync {
    type Join<M: ReadMode> = ReadAsync;
}

mod sealed {
    pub trait Sealed {
        /// 非同期でしか評価できないなら `true`。
        const ASYNC: bool;
    }
    impl Sealed for super::ReadSync {
        const ASYNC: bool = false;
    }
    impl Sealed for super::ReadAsync {
        const ASYNC: bool = true;
    }
}

/// [`Query`] の木に置く、読み方を消した入力源。
pub(crate) trait DynSource<V>: Send + Sync {
    /// [`SyncSource::read`] と同じ。同期の評価は [`ReadSync`] の [`Query`] からしか始まらないので、[`ReadAsync`] の入力源では呼ばれない。
    fn read<'a>(
        &'a self,
        targets: &[RangeId],
        token: &CancellationToken,
    ) -> Result<QueryIter<'a, V>, Error>;

    fn read_async<'a>(
        &'a self,
        targets: &'a [RangeId],
        token: &'a CancellationToken,
    ) -> QueryStream<'a, V>;

    /// `map` などが中の Query を包んだものなら `true`。名前を付けられる入力源と区別するのに使う。
    #[cfg(feature = "unstable")]
    fn is_transform(&self) -> bool {
        false
    }

    /// [`Source::location`] と同じ。
    #[cfg(feature = "unstable")]
    fn location(&self) -> Option<Location> {
        None
    }

    /// [`ReadAsync`] の入力源なら `true`。
    #[cfg(feature = "unstable")]
    fn is_async(&self) -> bool {
        false
    }
}

/// [`ReadSync`] の入力源を [`DynSource`] にする包み。
pub(crate) struct SyncBox<S>(pub(crate) S);

/// [`ReadAsync`] の入力源を [`DynSource`] にする包み。
pub(crate) struct AsyncBox<S>(pub(crate) S);

impl<S: SyncSource> DynSource<S::Value> for SyncBox<S> {
    fn read<'a>(
        &'a self,
        targets: &[RangeId],
        token: &CancellationToken,
    ) -> Result<QueryIter<'a, S::Value>, Error> {
        self.0.read(targets, token)
    }

    fn read_async<'a>(
        &'a self,
        targets: &'a [RangeId],
        token: &'a CancellationToken,
    ) -> QueryStream<'a, S::Value> {
        self.0.read_async(targets, token)
    }

    #[cfg(feature = "unstable")]
    fn location(&self) -> Option<Location> {
        self.0.location()
    }
}

impl<S: Source<Mode = ReadAsync>> DynSource<S::Value> for AsyncBox<S> {
    fn read<'a>(
        &'a self,
        _targets: &[RangeId],
        _token: &CancellationToken,
    ) -> Result<QueryIter<'a, S::Value>, Error> {
        unreachable!("ReadAsync の入力源を同期で評価した")
    }

    fn read_async<'a>(
        &'a self,
        targets: &'a [RangeId],
        token: &'a CancellationToken,
    ) -> QueryStream<'a, S::Value> {
        self.0.read_async(targets, token)
    }

    #[cfg(feature = "unstable")]
    fn location(&self) -> Option<Location> {
        self.0.location()
    }

    #[cfg(feature = "unstable")]
    fn is_async(&self) -> bool {
        true
    }
}

/// 二項演算子の定義。
pub trait BinaryOperator<V: SafeValue + 'static>: Send + Sync + OperatorSerialize {
    /// パラメーターの事前検証
    fn validate(&self) -> Result<(), Error> {
        Ok(())
    }

    /// [`QueryIter`] の制約を満たす `lhs` と `rhs` を受け取り、二項演算した結果を同じ制約を満たす列で返す。
    fn run<'a>(
        &'a self,
        lhs: QueryIter<'a, V>,
        rhs: QueryIter<'a, V>,
    ) -> Result<QueryIter<'a, V>, Error>;
}

/// 単項演算子の定義。
pub trait UnaryOperator<V: SafeValue + 'static>: Send + Sync + OperatorSerialize {
    /// パラメーターの事前検証
    fn validate(&self) -> Result<(), Error>;

    /// [`QueryIter`] の制約を満たす `input` を受け取り、単項演算した結果を同じ制約を満たす列で返す。
    fn run<'a>(&'a self, input: QueryIter<'a, V>) -> Result<QueryIter<'a, V>, Error>;

    /// 与えられた出力領域を計算するために必要な入力領域を `out` へ追加する。
    fn reverse_target(&self, output_target: RangeId, out: &mut Vec<RangeId>);
}

/// 演算子を [`QueryPlan`](crate::query::plan::QueryPlan) の JSON に書くための [`serde::Serialize`]。
/// `Serialize` はトレイトオブジェクトにできないので、erased-serde で `dyn` の演算子にも実装する。
/// 書き出せない演算子は、書き出そうとしたときにエラーを返す。
#[cfg(feature = "unstable")]
pub trait OperatorSerialize: erased_serde::Serialize {}
#[cfg(feature = "unstable")]
impl<T: erased_serde::Serialize + ?Sized> OperatorSerialize for T {}
#[cfg(not(feature = "unstable"))]
pub trait OperatorSerialize {}
#[cfg(not(feature = "unstable"))]
impl<T: ?Sized> OperatorSerialize for T {}

#[cfg(feature = "unstable")]
erased_serde::serialize_trait_object!(<V> UnaryOperator<V> where V: SafeValue + 'static);
#[cfg(feature = "unstable")]
erased_serde::serialize_trait_object!(<V> BinaryOperator<V> where V: SafeValue + 'static);
