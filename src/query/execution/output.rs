use crate::query::cancellation::CancellationToken;
use crate::query::query_iter::QueryIter;
use crate::query::{Node, ReadMode, ReadSync, SafeValue};
use crate::{Error, FlexId, RangeId, SingleId, SpatialIdMap, SpatialIdSet};
use alloc::vec::Vec;
use core::marker::PhantomData;

/// [`Query::get`](crate::query::Query::get) などの結果を順に返すイテレーター。
///
/// 検証や評価の開始に失敗すると、最初の要素として [`Err`] を返して終わる。
/// 読み出しや演算に失敗すると、その位置で [`Err`] を返す。
///
/// 要素は [`RangeId`] で返す。木が保持する [`FlexId`] のまま受け取るには [`QueryOutput::flex_ids`]、
/// 各要素を [`SingleId`] へ展開するには [`QueryOutput::single_ids`] を使う。
///
/// 返す要素は互いに素である。全体を評価したときと [`Query::get_overlapping`](crate::query::Query::get_overlapping) の結果は FlexId の Z-order 列になるが、
/// [`Query::get`](crate::query::Query::get) で `targets` に切り取った結果は、`targets` の形によって順序が前後することがある。
///
/// `M` が [`ReadAsync`](crate::query::ReadAsync) のときは、[`next_async`](Self::next_async) でしか読めない。
pub struct QueryOutput<'a, V: SafeValue + 'static, M: ReadMode = ReadSync> {
    query: &'a Node<V>,
    targets: Vec<RangeId>,
    // 全体を評価するときは、範囲との交差も切り取りも要らない
    whole: bool,
    clip: bool,
    // `targets` の和。要素との共通部分を、互いに素な FlexId の Z-order 列で取り出すのに使う
    clipper: Option<SpatialIdSet>,
    // 切り取った断片を、返す順の逆に積んでおく
    pending: Vec<(FlexId, V)>,
    token: CancellationToken,
    stream: Option<QueryIter<'a, V>>,
    finished: bool,
    mode: PhantomData<fn() -> M>,
}

impl<'a, V: SafeValue + 'static, M: ReadMode> QueryOutput<'a, V, M> {
    pub(super) fn new(
        query: &'a Node<V>,
        targets: Vec<RangeId>,
        token: &CancellationToken,
        clip: bool,
    ) -> Self {
        Self {
            query,
            whole: targets == [RangeId::WHOLE],
            targets,
            clip,
            clipper: None,
            pending: Vec::new(),
            token: token.clone(),
            stream: None,
            finished: false,
            mode: PhantomData,
        }
    }
}

impl<'a, V: SafeValue + 'static> QueryOutput<'a, V> {
    /// 結果を [`SpatialIdMap`] にして返す。
    pub fn into_map(self) -> Result<SpatialIdMap<V>, Error> {
        self.flex_ids().collect()
    }

    /// 結果を [`SpatialIdSet`] にして返す。
    pub fn into_set(self) -> Result<SpatialIdSet, Error> {
        self.flex_ids().map(|res| res.map(|(id, _)| id)).collect()
    }

    /// 結果を [`FlexId`] で順に返すイテレーターにする。
    ///
    /// 要素の順序や評価の進み方、エラーの返し方は、この [`QueryOutput`] 自身を読む場合と同じ。
    /// [`QueryOutput`] 自身は同じ領域を [`RangeId`] で返す。
    pub fn flex_ids(mut self) -> impl Iterator<Item = Result<(FlexId, V), Error>> + 'a {
        core::iter::from_fn(move || self.next_flex())
    }

    /// 各要素を [`SingleId`] へ展開して順に返すイテレーターにする。
    ///
    /// 評価の進み方やエラーの返し方は、この [`QueryOutput`] 自身を読む場合と同じ。
    pub fn single_ids(self) -> impl Iterator<Item = Result<(SingleId, V), Error>> + 'a {
        self.flex_ids().flat_map(|res| {
            let (singles, err) = match res {
                Ok((id, value)) => (
                    Some(
                        id.single_ids()
                            .map(move |single| Ok((single, value.clone()))),
                    ),
                    None,
                ),
                Err(e) => (None, Some(Err(e))),
            };
            err.into_iter().chain(singles.into_iter().flatten())
        })
    }

    fn next_flex(&mut self) -> Option<Result<(FlexId, V), Error>> {
        if self.stream.is_none() && !self.finished {
            let stream = self.start();
            if let Err(e) = self.begin(stream) {
                return Some(Err(e));
            }
        }
        self.pull()
    }

    fn start(&mut self) -> Result<QueryIter<'a, V>, Error> {
        self.prepare()?;
        self.query.stream_within(self.targets.clone(), &self.token)
    }
}

impl<V: SafeValue + 'static> Iterator for QueryOutput<'_, V> {
    type Item = Result<(RangeId, V), Error>;

    fn next(&mut self) -> Option<Self::Item> {
        Some(
            self.next_flex()?
                .map(|(id, value)| (RangeId::from(id), value)),
        )
    }
}

impl<'a, V: SafeValue + 'static, M: ReadMode> QueryOutput<'a, V, M> {
    /// [`Iterator::next`] と同じ要素を返すが、入力源を [`Source::read_async`](crate::query::Source::read_async) で読む。
    ///
    /// 最初の呼び出しで、全ての入力源から評価に要る範囲を非同期に読む。そのあとの演算と、2 件目からの要素は同期で返す。
    /// [`ReadAsync`](crate::query::ReadAsync) の入力源を含み、同期では評価できない [`Query`](crate::query::Query) も評価できる。
    ///
    /// ```
    /// # use spatial_id::collection::mem::SpatialIdMap;
    /// # use spatial_id::query::Source;
    /// # async fn run() -> Result<(), spatial_id::Error> {
    /// # let table = SpatialIdMap::<u32>::new();
    /// let mut map = SpatialIdMap::new();
    /// let query = table.query().filter_values(|v| (10..20).contains(v));
    /// let mut output = query.get(..);
    /// while let Some(item) = output.next_async().await {
    ///     let (id, value) = item?;
    ///     map.insert(id, value);
    /// }
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// # エラー
    ///
    /// [`Iterator::next`] と同じ。
    pub async fn next_async(&mut self) -> Option<Result<(RangeId, V), Error>> {
        Some(
            self.next_flex_async()
                .await?
                .map(|(id, value)| (RangeId::from(id), value)),
        )
    }

    /// [`next_flex`](Self::next_flex) と同じ要素を返すが、評価を [`start_async`](Self::start_async) で始める。
    async fn next_flex_async(&mut self) -> Option<Result<(FlexId, V), Error>> {
        if self.stream.is_none() && !self.finished {
            let stream = self.start_async().await;
            if let Err(e) = self.begin(stream) {
                return Some(Err(e));
            }
        }
        self.pull()
    }

    /// [`start`](Self::start) と同じく評価を始めるが、入力源を [`Source::read_async`](crate::query::Source::read_async) で読む。
    async fn start_async(&mut self) -> Result<QueryIter<'a, V>, Error> {
        self.prepare()?;
        self.query
            .stream_within_async(self.targets.clone(), self.token.clone())
            .await
    }

    /// 評価を始める前に、Query を検証し、切り取りに使う範囲を用意する。
    fn prepare(&mut self) -> Result<(), Error> {
        self.query.validate()?;
        if self.clip && !self.whole {
            self.clipper = Some(self.targets.iter().copied().collect());
        }
        Ok(())
    }

    /// 評価を始めた結果 `stream` を受け取る。失敗したら、以降は何も返さないようにしてそのエラーを返す。
    fn begin(&mut self, stream: Result<QueryIter<'a, V>, Error>) -> Result<(), Error> {
        let stream = stream.inspect_err(|_| self.finished = true)?;
        self.stream = Some(stream);
        Ok(())
    }

    /// 始めた評価から、`targets` の中にある部分を 1 件取り出す。始めていなければ [`None`]。
    fn pull(&mut self) -> Option<Result<(FlexId, V), Error>> {
        loop {
            if let Some(piece) = self.pending.pop() {
                return Some(Ok(piece));
            }
            let (id, value) = match self.stream.as_mut()?.next()? {
                Ok(item) => item,
                Err(e) => return Some(Err(e)),
            };
            if self.whole {
                return Some(Ok((id, value)));
            }
            // 入力源や演算は範囲の外にはみ出した要素も返しうるので、範囲の中にある部分だけを残す
            match &self.clipper {
                None => {
                    if self.targets.iter().any(|t| id.intersects_range(t)) {
                        return Some(Ok((id, value)));
                    }
                }
                Some(clipper) => {
                    let start = self.pending.len();
                    self.pending.extend(
                        clipper
                            .get(id)
                            .flex_ids()
                            .map(|piece| (piece, value.clone())),
                    );
                    self.pending[start..].reverse();
                }
            }
        }
    }
}
