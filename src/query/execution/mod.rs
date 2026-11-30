use super::Query;
use super::query_iter::{BoxFuture, QueryIter};
use super::traits::UnaryOperator;
use crate::query::cancellation::CancellationToken;
use crate::query::{Node, ReadMode, ReadSync, SafeValue};
use crate::{Error, QueryError, RangeId};
use alloc::boxed::Box;
use alloc::vec::Vec;
use futures_util::{StreamExt, future};

mod output;
mod targets;
#[cfg(test)]
mod test;

pub use output::QueryOutput;
pub use targets::IntoTargets;

// Queryの検証
impl<V: SafeValue + 'static, M: ReadMode> Query<V, M> {
    /// 実行までに全てのQueryのパラメーターが正常値の範囲内か検証する。
    pub fn validate(&self) -> Result<(), Error> {
        self.0.validate()
    }
}

impl<V: SafeValue + 'static> Node<V> {
    fn validate(&self) -> Result<(), Error> {
        match self {
            Node::Source(_) => Ok(()),
            Node::Unary(ops, input) => {
                input.validate()?;
                for op in ops {
                    op.validate()?;
                }
                Ok(())
            }
            Node::Binary(op, lhs, rhs) => {
                lhs.validate()?;
                rhs.validate()?;
                op.validate()
            }
            Node::Error(e) => Err(e.clone()),
        }
    }
}

// Queryの評価
impl<V: SafeValue + 'static, M: ReadMode> Query<V, M> {
    /// Query を評価し、`targets` の中にある部分を返す。
    ///
    /// 戻り値の [`QueryOutput`] は `Result<(RangeId, V), Error>` を返すイテレーターで、
    /// 評価は最初の要素を読むときに始まり、読んだ分だけ進む。
    /// 木が保持する [`FlexId`](crate::FlexId) のまま受け取るには [`QueryOutput::flex_ids`]、
    /// 各要素を [`SingleId`](crate::SingleId) へ展開するには [`QueryOutput::single_ids`] を使う。
    /// まとめて [`SpatialIdMap`](crate::SpatialIdMap) で受け取るには [`QueryOutput::into_map`] を、[`SpatialIdSet`](crate::SpatialIdSet) で受け取るには [`QueryOutput::into_set`] を使う。
    ///
    /// # 評価する範囲の指定
    ///
    /// `targets` には [`IntoTargets`] を実装した値を渡す。
    /// 範囲を指定すると、その範囲の出力を得るのに必要な入力領域を各演算から逆算し、その部分だけを評価する。
    ///
    /// 全体を評価するには `..` を渡す。
    ///
    /// ```
    /// # use spatial_id::collection::mem::SpatialIdMap;
    /// # use spatial_id::query::Source;
    /// # let table = SpatialIdMap::<u32>::new();
    /// let result = table
    ///     .query()
    ///     .filter_values(|v| (10..20).contains(v))
    ///     .get(..)
    ///     .into_map()?;
    /// # Ok::<(), spatial_id::Error>(())
    /// ```
    ///
    /// 1つの範囲は、[`SingleId`](crate::SingleId)・[`RangeId`]・[`FlexId`](crate::FlexId) のどれでも渡せる。
    ///
    /// ```
    /// # use spatial_id::collection::mem::SpatialIdMap;
    /// # use spatial_id::query::Source;
    /// # use spatial_id::SingleId;
    /// # let table = SpatialIdMap::<u32>::new();
    /// let result = table
    ///     .query()
    ///     .filter_values(|v| (10..20).contains(v))
    ///     .get(SingleId::new(20, 0, 100, 0)?)
    ///     .into_map()?;
    /// # Ok::<(), spatial_id::Error>(())
    /// ```
    ///
    /// ```
    /// # use spatial_id::collection::mem::SpatialIdMap;
    /// # use spatial_id::query::Source;
    /// # use spatial_id::RangeId;
    /// # let table = SpatialIdMap::<u32>::new();
    /// let result = table
    ///     .query()
    ///     .filter_values(|v| (10..20).contains(v))
    ///     .get(RangeId::new(20, [0, 3], [100, 199], [0, 99])?)
    ///     .into_map()?;
    /// # Ok::<(), spatial_id::Error>(())
    /// ```
    ///
    /// ```
    /// # use spatial_id::collection::mem::SpatialIdMap;
    /// # use spatial_id::query::Source;
    /// # use spatial_id::FlexId;
    /// # let table = SpatialIdMap::<u32>::new();
    /// let result = table
    ///     .query()
    ///     .filter_values(|v| (10..20).contains(v))
    ///     .get(FlexId::new(20, 0, 18, 25, 18, 0)?)
    ///     .into_map()?;
    /// # Ok::<(), spatial_id::Error>(())
    /// ```
    ///
    /// 複数の範囲も指定できる。
    ///
    /// ```
    /// # use spatial_id::collection::mem::SpatialIdMap;
    /// # use spatial_id::query::Source;
    /// # use spatial_id::SingleId;
    /// # let table = SpatialIdMap::<u32>::new();
    /// let a = SingleId::new(20, 0, 100, 0)?;
    /// let b = SingleId::new(20, 0, 101, 0)?;
    /// let result = table
    ///     .query()
    ///     .filter_values(|v| (10..20).contains(v))
    ///     .get([a, b])
    ///     .into_map()?;
    /// # Ok::<(), spatial_id::Error>(())
    /// ```
    ///
    /// ```
    /// # use spatial_id::collection::mem::SpatialIdMap;
    /// # use spatial_id::query::Source;
    /// # use spatial_id::SingleId;
    /// # let table = SpatialIdMap::<u32>::new();
    /// # let (a, b) = (SingleId::new(20, 0, 100, 0)?, SingleId::new(20, 0, 101, 0)?);
    /// let targets = vec![a, b];
    /// let result = table
    ///     .query()
    ///     .filter_values(|v| (10..20).contains(v))
    ///     .get(targets)
    ///     .into_map()?;
    /// # Ok::<(), spatial_id::Error>(())
    /// ```
    ///
    /// ```
    /// # use spatial_id::collection::mem::SpatialIdMap;
    /// # use spatial_id::query::Source;
    /// # use spatial_id::SingleId;
    /// # let table = SpatialIdMap::<u32>::new();
    /// # let targets = vec![SingleId::new(20, 0, 100, 0)?, SingleId::new(20, 0, 101, 0)?];
    /// let result = table
    ///     .query()
    ///     .filter_values(|v| (10..20).contains(v))
    ///     .get(&targets[..])
    ///     .into_map()?;
    /// # Ok::<(), spatial_id::Error>(())
    /// ```
    ///
    /// 返す要素は `targets` で切り取る。`targets` が互いに重なっていても、同じ場所を2回返すことはない。
    /// 切り取った要素は互いに素だが、FlexId の Z-order 列になるとは限らない（並びは [`RangeId`] にしても変わらない）。
    /// 切り取らずに、`targets` と交差する要素をそのまま受け取るには [`get_overlapping`](Self::get_overlapping) を使う。
    ///
    /// # 結果の受け取り方
    ///
    /// [`SpatialIdMap`](crate::SpatialIdMap) で受け取る。
    ///
    /// ```
    /// # use spatial_id::collection::mem::SpatialIdMap;
    /// # use spatial_id::query::Source;
    /// # let table = SpatialIdMap::<u32>::new();
    /// let result = table
    ///     .query()
    ///     .filter_values(|v| (10..20).contains(v))
    ///     .get(..)
    ///     .into_map()?;
    /// # Ok::<(), spatial_id::Error>(())
    /// ```
    ///
    /// [`SpatialIdSet`](crate::SpatialIdSet) で受け取る。
    ///
    /// ```
    /// # use spatial_id::collection::mem::SpatialIdMap;
    /// # use spatial_id::query::Source;
    /// # let table = SpatialIdMap::<u32>::new();
    /// let result = table
    ///     .query()
    ///     .filter_values(|v| (10..20).contains(v))
    ///     .get(..)
    ///     .into_set()?;
    /// # Ok::<(), spatial_id::Error>(())
    /// ```
    ///
    /// イテレーターで受け取る。読んだ分だけ評価が進むので、途中で読むのをやめれば残りは評価しない。
    ///
    /// ```
    /// # use spatial_id::collection::mem::SpatialIdMap;
    /// # use spatial_id::query::Source;
    /// # let table = SpatialIdMap::<u32>::new();
    /// for item in table.query().filter_values(|v| (10..20).contains(v)).get(..) {
    ///     let (id, value) = item?;
    /// }
    /// # Ok::<(), spatial_id::Error>(())
    /// ```
    ///
    /// # エラー
    ///
    /// - 演算のパラメーターの検証に失敗すると、最初の要素として [`Err`] を返して終わる。
    /// - 入力源の読み出しや演算に失敗すると、その位置で [`Err`] を返す。
    /// - [`QueryOutput::into_map`] や [`QueryOutput::into_set`] は、最初に出た [`Err`] を返す。
    ///
    /// # 借用
    ///
    /// [`QueryOutput`] は Query を借用する。1つの式や `for` 文の中で使うならそのまま書けるが、
    /// [`QueryOutput`] を変数に取っておくときは、先に Query を変数に束縛する。
    ///
    /// ```
    /// # use spatial_id::collection::mem::SpatialIdMap;
    /// # use spatial_id::query::Source;
    /// # let table = SpatialIdMap::<u32>::new();
    /// let query = table.query().filter_values(|v| (10..20).contains(v));
    /// let output = query.get(..);
    /// # Ok::<(), spatial_id::Error>(())
    /// ```
    ///
    /// 全体を評価して [`SpatialIdMap`](crate::SpatialIdMap) や [`SpatialIdSet`](crate::SpatialIdSet) で受け取るだけなら、[`Query::into_map`] と [`Query::into_set`] で `get(..)` を省ける。
    ///
    /// 評価を途中で打ち切りたいときは [`get_cancellable`](Self::get_cancellable) を使う。
    pub fn get(&self, targets: impl IntoTargets) -> QueryOutput<'_, V, M> {
        self.get_cancellable(targets, &CancellationToken::never())
    }

    /// [`get`](Self::get) と同じく評価する。`token` がキャンセルされると、評価の途中で気づき次第 [`QueryError::Cancelled`] を返す。
    ///
    /// ```
    /// # use spatial_id::Error;
    /// # use spatial_id::query::QueryError;
    /// # use spatial_id::collection::mem::SpatialIdMap;
    /// # use spatial_id::query::{CancellationToken, Source};
    /// # let table = SpatialIdMap::<u32>::new();
    /// let token = CancellationToken::new();
    /// token.cancel(); // 別のスレッドなどから呼ぶ
    ///
    /// let result = table
    ///     .query()
    ///     .filter_values(|v| (10..20).contains(v))
    ///     .get_cancellable(.., &token)
    ///     .into_map();
    /// assert_eq!(result, Err(Error::Query(QueryError::Cancelled)));
    /// ```
    pub fn get_cancellable(
        &self,
        targets: impl IntoTargets,
        token: &CancellationToken,
    ) -> QueryOutput<'_, V, M> {
        self.evaluate(targets, token, true)
    }

    /// [`get`](Self::get) と同じく評価するが、返す要素を `targets` で切り取らない。
    ///
    /// `targets` と交差する要素をそのまま返すので、`targets` からはみ出した、より大きな [`FlexId`](crate::FlexId) が返ることがある。
    ///
    /// ```
    /// # use spatial_id::collection::mem::SpatialIdMap;
    /// # use spatial_id::query::Source;
    /// # use spatial_id::SingleId;
    /// # let table = SpatialIdMap::<u32>::new();
    /// let result = table
    ///     .query()
    ///     .filter_values(|v| (10..20).contains(v))
    ///     .get_overlapping(SingleId::new(20, 0, 100, 0)?)
    ///     .into_map()?;
    /// # Ok::<(), spatial_id::Error>(())
    /// ```
    pub fn get_overlapping(&self, targets: impl IntoTargets) -> QueryOutput<'_, V, M> {
        self.evaluate(targets, &CancellationToken::never(), false)
    }

    /// [`get_overlapping`](Self::get_overlapping) と同じく評価する。`token` がキャンセルされると、評価の途中で気づき次第 [`QueryError::Cancelled`] を返す。
    ///
    /// ```
    /// # use spatial_id::collection::mem::SpatialIdMap;
    /// # use spatial_id::query::{CancellationToken, Source};
    /// # use spatial_id::SingleId;
    /// # let table = SpatialIdMap::<u32>::new();
    /// let token = CancellationToken::new();
    /// let result = table
    ///     .query()
    ///     .filter_values(|v| (10..20).contains(v))
    ///     .get_overlapping_cancellable(SingleId::new(20, 0, 100, 0)?, &token)
    ///     .into_map()?;
    /// # Ok::<(), spatial_id::Error>(())
    /// ```
    pub fn get_overlapping_cancellable(
        &self,
        targets: impl IntoTargets,
        token: &CancellationToken,
    ) -> QueryOutput<'_, V, M> {
        self.evaluate(targets, token, false)
    }

    fn evaluate(
        &self,
        targets: impl IntoTargets,
        token: &CancellationToken,
        clip: bool,
    ) -> QueryOutput<'_, V, M> {
        QueryOutput::new(&self.0, targets.into_targets(), token, clip)
    }
}

impl<V: SafeValue + 'static> Query<V, ReadSync> {
    /// Query を全体で評価し、結果を [`SpatialIdMap`](crate::SpatialIdMap) にして返す。
    ///
    /// `self.get(..).into_map()` と同じ。範囲を指定するときや、結果を順に読むときは [`get`](Self::get) を使う。
    ///
    /// ```
    /// # use spatial_id::collection::mem::SpatialIdMap;
    /// # use spatial_id::query::Source;
    /// # let table = SpatialIdMap::<u32>::new();
    /// let map = table.query().filter_values(|v| (10..20).contains(v)).into_map()?;
    /// # Ok::<(), spatial_id::Error>(())
    /// ```
    pub fn into_map(self) -> Result<crate::SpatialIdMap<V>, Error> {
        self.get(..).into_map()
    }

    /// Query を全体で評価し、結果を [`SpatialIdSet`](crate::SpatialIdSet) にして返す。
    ///
    /// `self.get(..).into_set()` と同じ。
    ///
    /// ```
    /// # use spatial_id::collection::mem::SpatialIdMap;
    /// # use spatial_id::query::Source;
    /// # let table = SpatialIdMap::<u32>::new();
    /// let set = table.query().filter_values(|v| (10..20).contains(v)).into_set()?;
    /// # Ok::<(), spatial_id::Error>(())
    /// ```
    pub fn into_set(self) -> Result<crate::SpatialIdSet, Error> {
        self.get(..).into_set()
    }
}

impl<V: SafeValue + 'static> Node<V> {
    /// 検証を行わずに、出力領域 `bounds` を得るのに必要な部分だけを評価した列を返す。
    ///
    /// `token` がキャンセルされると、AST を辿る途中か列を読む途中で [`QueryError::Cancelled`] を返す。
    pub(crate) fn stream_within<'a>(
        &'a self,
        bounds: Vec<RangeId>,
        token: &CancellationToken,
    ) -> Result<QueryIter<'a, V>, Error> {
        if token.is_cancelled() {
            return Err(Error::Query(QueryError::Cancelled));
        }
        if bounds.is_empty() {
            return Ok(QueryIter::new(core::iter::empty()));
        }

        match self {
            Node::Source(s) => {
                let stream = s.read(&bounds, token)?;
                if token.is_never() {
                    return Ok(stream);
                }
                Ok(QueryIter::new(stream.map(token.checker())))
            }
            Node::Unary(ops, input) => {
                let req = Self::input_bounds(ops, bounds);
                if req.is_empty() {
                    return Ok(QueryIter::new(core::iter::empty()));
                }
                let input_stream = input.stream_within(req, token)?;
                Self::run_unary_chain(ops, input_stream, token)
            }
            Node::Binary(op, lhs, rhs) => {
                let lhs_bounds = bounds.clone();
                // wasm32 では非 Send な JS コールバックを呼び出し元スレッドに留めるため、別スレッドへ分岐しない。
                #[cfg(all(feature = "rayon", not(target_arch = "wasm32")))]
                let (l, r) = rayon::join(
                    || lhs.stream_within(lhs_bounds, token),
                    || rhs.stream_within(bounds, token),
                );
                #[cfg(not(all(feature = "rayon", not(target_arch = "wasm32"))))]
                let (l, r) = (
                    lhs.stream_within(lhs_bounds, token),
                    rhs.stream_within(bounds, token),
                );
                op.run(l?, r?)
            }
            Node::Error(e) => Err(e.clone()),
        }
    }

    /// [`stream_within`](Self::stream_within) と同じ列を、入力源を [`Source::read_async`](crate::query::Source::read_async) で読んで組み立てる。
    ///
    /// 入力源の列は、演算に渡す前に全て読む。二項演算の左右は並行に読む。
    pub(crate) fn stream_within_async<'a>(
        &'a self,
        bounds: Vec<RangeId>,
        token: CancellationToken,
    ) -> BoxFuture<'a, Result<QueryIter<'a, V>, Error>> {
        Box::pin(async move {
            if token.is_cancelled() {
                return Err(Error::Query(QueryError::Cancelled));
            }
            if bounds.is_empty() {
                return Ok(QueryIter::new(core::iter::empty()));
            }

            match self {
                Node::Source(s) => {
                    let mut stream = s.read_async(&bounds, &token);
                    if !token.is_never() {
                        stream = Box::pin(stream.map(token.checker()));
                    }
                    let mut items = Vec::new();
                    while let Some(item) = stream.next().await {
                        // 失敗した位置で列を終える。同期の評価と同じく、エラーは読んだ要素のあとに返す
                        let failed = item.is_err();
                        items.push(item);
                        if failed {
                            break;
                        }
                    }
                    Ok(QueryIter::new(items.into_iter()))
                }
                Node::Unary(ops, input) => {
                    let req = Self::input_bounds(ops, bounds);
                    if req.is_empty() {
                        return Ok(QueryIter::new(core::iter::empty()));
                    }
                    let input_stream = input.stream_within_async(req, token.clone()).await?;
                    Self::run_unary_chain(ops, input_stream, &token)
                }
                Node::Binary(op, lhs, rhs) => {
                    // 片方が失敗したら、もう片方は drop して読むのを止める
                    let (l, r) = future::try_join(
                        lhs.stream_within_async(bounds.clone(), token.clone()),
                        rhs.stream_within_async(bounds, token.clone()),
                    )
                    .await?;
                    op.run(l, r)
                }
                Node::Error(e) => Err(e.clone()),
            }
        })
    }

    /// 入れ子の Query を入力源として読む。[`validate`](Self::validate) は入力源の中まで辿らないので、ここで検証してから評価する。
    pub(crate) fn stream_validated<'a>(
        &'a self,
        targets: &[RangeId],
        token: &CancellationToken,
    ) -> Result<QueryIter<'a, V>, Error> {
        self.validate()?;
        self.stream_within(targets.to_vec(), token)
    }

    /// [`stream_validated`](Self::stream_validated) と同じ列を、入力源を非同期に読んで組み立てる。
    pub(crate) fn stream_validated_async<'a>(
        &'a self,
        targets: &[RangeId],
        token: &CancellationToken,
    ) -> BoxFuture<'a, Result<QueryIter<'a, V>, Error>> {
        let (targets, token) = (targets.to_vec(), token.clone());
        Box::pin(async move {
            self.validate()?;
            self.stream_within_async(targets, token).await
        })
    }

    /// 単項演算の並びを順に適用する。
    fn run_unary_chain<'a>(
        ops: &'a [impl core::borrow::Borrow<dyn UnaryOperator<V>>],
        mut stream: QueryIter<'a, V>,
        token: &CancellationToken,
    ) -> Result<QueryIter<'a, V>, Error> {
        for op in ops {
            if token.is_cancelled() {
                return Err(Error::Query(QueryError::Cancelled));
            }

            stream = op.borrow().run(stream)?;
        }
        Ok(stream)
    }

    /// 単項演算の並び `ops` が出力領域 `bounds` を得るのに要る入力領域。
    fn input_bounds(ops: &[Box<dyn UnaryOperator<V>>], bounds: Vec<RangeId>) -> Vec<RangeId> {
        ops.iter().rev().fold(bounds, |req, op| {
            let mut next = Vec::with_capacity(req.len());
            for r in req {
                op.reverse_target(r, &mut next);
            }
            next.sort_unstable();
            next.dedup();
            next
        })
    }
}
