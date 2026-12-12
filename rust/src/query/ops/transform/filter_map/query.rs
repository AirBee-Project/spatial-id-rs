use super::TryFilterMap;
use crate::query::{Query, QueryNode, ReadMode, SafeValue};
use crate::{Error, FlexId};
use alloc::sync::Arc;

impl<V: SafeValue + 'static, M: ReadMode> Query<V, M> {
    /// 各要素の [`FlexId`] と値を `f` に渡し、`Ok(Some(_))` なら値を写し、`Ok(None)` なら取り除く。
    /// [`Err`] を返した時点で変換を打ち切り、そのエラーを評価結果として返す。
    /// [`FlexId`] は変えられない。値は別の型へ写せる。
    ///
    /// `f` に渡る [`FlexId`] は、同じ値を持つ領域の断片である。切れ方は木の状態や
    /// [`get`](Self::get) に渡す範囲によって変わるので、`f` の結果が切れ方に左右されないようにする。
    /// 値だけを見るなら [`filter_values`](Self::filter_values) と [`map_values`](Self::map_values) を使う。
    pub fn try_filter_map<U, E, F>(self, f: F) -> Query<U, M>
    where
        U: SafeValue + 'static,
        E: Into<Error>,
        F: Fn(FlexId, V) -> Result<Option<U>, E> + Send + Sync + 'static,
    {
        let source = TryFilterMap::new(self.0, move |id, value| f(id, value).map_err(Into::into));
        Query::new(QueryNode::Source(Arc::new(source)))
    }
}
