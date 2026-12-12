use crate::query::query_iter::{BoxFuture, QueryIter};
use crate::query::{QueryNode, ReadMode, ReadSync, SafeValue};
use crate::{Error, FlexId, RangeId, SingleId, SpatialIdSet};
use alloc::vec::Vec;
use core::marker::PhantomData;
use core::pin::Pin;
use core::task::{Context, Poll, ready};
use futures_util::{FutureExt, Stream};

/// [`Query::get`](crate::query::Query::get) などの結果を順に返す列。
///
/// [`Stream`] として読むと、入力源を [`Source::read_async`](crate::query::Source::read_async) で読む。
/// `M` が [`ReadSync`] のときは [`Iterator`] としても読め、入力源を [`SyncSource::read`](crate::query::SyncSource::read) で読む。
/// 結果をまとめて受け取るには、[`Iterator::collect`] や `TryStreamExt::try_collect` で受け取るコレクションに集める。
///
/// ```
/// # use spatial_id::collection::mem::SpatialIdMap;
/// # use spatial_id::query::Source;
/// # let table = SpatialIdMap::<u32>::new();
/// let map: SpatialIdMap<u32> = table.query().get(..).collect::<Result<_, _>>()?;
/// # Ok::<(), spatial_id::Error>(())
/// ```
///
/// 検証や評価の開始に失敗すると、最初の要素として [`Err`] を返して終わる。
/// 読み出しや演算に失敗すると、その位置で [`Err`] を返す。
///
/// 要素は [`RangeId`] で返す。木が保持する [`FlexId`] のまま受け取るには [`QueryOutput::flex_ids`]、
/// 各要素を [`SingleId`] へ展開するには [`QueryOutput::single_ids`] を使う。
///
/// 返す要素は互いに素である。全体を評価したときと [`Query::get_overlapping`](crate::query::Query::get_overlapping) の結果は FlexId の Z-order 列になるが、
/// [`Query::get`](crate::query::Query::get) で `targets` に切り取った結果は、`targets` の形によって順序が前後することがある。
pub struct QueryOutput<'a, V: SafeValue + 'static, M: ReadMode = ReadSync> {
    query: &'a QueryNode<V>,
    targets: Vec<RangeId>,
    filter: Filter,
    // 切り取った断片を、返す順の逆に積んでおく
    pending: Vec<(FlexId, V)>,
    state: State<'a, V>,
    mode: PhantomData<fn() -> M>,
}

/// 評価した要素を `targets` でどう絞るか。
enum Filter {
    /// 全体を評価するので、範囲との交差も切り取りも要らない
    Whole,
    /// `targets` と交差する要素をそのまま返す
    Overlapping,
    /// `targets` の和。要素との共通部分を、互いに素な FlexId の Z-order 列で取り出すのに使う
    Clip(SpatialIdSet),
}

enum State<'a, V> {
    Idle,
    /// Stream として読むときの、評価を始めている途中
    Starting(BoxFuture<'a, Result<QueryIter<'a, V>, Error>>),
    Running(QueryIter<'a, V>),
    Done,
}

impl<'a, V: SafeValue + 'static, M: ReadMode> QueryOutput<'a, V, M> {
    pub(super) fn new(query: &'a QueryNode<V>, targets: Vec<RangeId>, clip: bool) -> Self {
        let filter = if targets == [RangeId::WHOLE] {
            Filter::Whole
        } else if clip {
            Filter::Clip(targets.iter().copied().collect())
        } else {
            Filter::Overlapping
        };
        Self {
            query,
            targets,
            filter,
            pending: Vec::new(),
            state: State::Idle,
            mode: PhantomData,
        }
    }
}

impl<'a, V: SafeValue + 'static> QueryOutput<'a, V> {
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
        if let State::Idle = self.state {
            let stream = self
                .query
                .validate()
                .and_then(|()| self.query.stream_within(self.targets.clone()));
            if let Err(e) = self.begin(stream) {
                return Some(Err(e));
            }
        }
        self.pull()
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

// 中身を pin したまま参照することはないので、`V` によらず動かしてよい
impl<V: SafeValue + 'static, M: ReadMode> Unpin for QueryOutput<'_, V, M> {}

impl<V: SafeValue + 'static, M: ReadMode> Stream for QueryOutput<'_, V, M> {
    type Item = Result<(RangeId, V), Error>;

    /// [`Iterator::next`] と同じ要素を返す。最初の要素を読むときに、全ての入力源から評価に要る範囲を非同期に読み、
    /// そのあとの演算と 2 件目からの要素は同期で返す。
    fn poll_next(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let this = self.get_mut();
        if let State::Idle = this.state {
            if let Err(e) = this.query.validate() {
                this.state = State::Done;
                return Poll::Ready(Some(Err(e)));
            }
            this.state = State::Starting(this.query.stream_within_async(this.targets.clone()));
        }
        if let State::Starting(starting) = &mut this.state {
            let stream = ready!(starting.poll_unpin(cx));
            if let Err(e) = this.begin(stream) {
                return Poll::Ready(Some(Err(e)));
            }
        }
        Poll::Ready(
            this.pull()
                .map(|item| item.map(|(id, value)| (RangeId::from(id), value))),
        )
    }
}

impl<'a, V: SafeValue + 'static, M: ReadMode> QueryOutput<'a, V, M> {
    /// 評価を始めた結果 `stream` を受け取る。失敗したら、以降は何も返さないようにしてそのエラーを返す。
    fn begin(&mut self, stream: Result<QueryIter<'a, V>, Error>) -> Result<(), Error> {
        self.state = match stream {
            Ok(stream) => State::Running(stream),
            Err(e) => {
                self.state = State::Done;
                return Err(e);
            }
        };
        Ok(())
    }

    /// 始めた評価から、`targets` の中にある部分を 1 件取り出す。始めていなければ [`None`]。
    fn pull(&mut self) -> Option<Result<(FlexId, V), Error>> {
        loop {
            if let Some(piece) = self.pending.pop() {
                return Some(Ok(piece));
            }
            let State::Running(stream) = &mut self.state else {
                return None;
            };
            let (id, value) = match stream.next()? {
                Ok(item) => item,
                Err(e) => return Some(Err(e)),
            };
            // 入力源や演算は範囲の外にはみ出した要素も返しうるので、範囲の中にある部分だけを残す
            match &self.filter {
                Filter::Whole => return Some(Ok((id, value))),
                Filter::Overlapping => {
                    if self.targets.iter().any(|t| id.intersects_range(t)) {
                        return Some(Ok((id, value)));
                    }
                }
                Filter::Clip(clipper) => {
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
