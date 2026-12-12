//! [`SpatialIdMap`](crate::collection::mem::SpatialIdMap) などのデータを組み合わせて変換する [`Query`]。

mod cancellation;
mod execution;
pub mod merge_policy;
pub(crate) mod ops;
mod query_iter;
mod traits;

pub use crate::error::QueryError;
pub use cancellation::CancellationToken;
pub use execution::{IntoTargets, QueryOutput};
pub use ops::unary::falloff::FalloffPattern;
pub use query_iter::{QueryIter, QueryStream};
pub(crate) use traits::{AsyncBox, BinaryOperator, DynSource, SyncBox, UnaryOperator};
pub use traits::{ReadAsync, ReadMode, ReadSync, SafeValue, Source, SyncSource};

use crate::Error;
use alloc::boxed::Box;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;
use core::marker::PhantomData;

/// 空間IDのデータを組み合わせて変換するクエリ。
///
/// `M` は評価の仕方を表す。[`ReadAsync`] の入力源を含むと `M` も [`ReadAsync`] になり、非同期でしか評価できない。
pub struct Query<V: SafeValue + 'static, M: ReadMode = ReadSync>(
    QueryNode<V>,
    PhantomData<fn() -> M>,
);

/// 子の読み方は親の `M` に含まれるので、子は読み方を区別せずに持つ。
///
/// 演算子と入力源は [`Arc`] で持ち、木を複製しても中身を写さずに済むようにする。
#[derive(Clone)]
pub(crate) enum QueryNode<V: SafeValue + 'static> {
    /// 演算の起点
    Source(Arc<dyn DynSource<V>>),

    /// 連続した単項演算子
    Unary(Vec<Arc<dyn UnaryOperator<V>>>, Box<QueryNode<V>>),

    /// 二項演算
    Binary(
        Arc<dyn BinaryOperator<V>>,
        Box<QueryNode<V>>,
        Box<QueryNode<V>>,
    ),

    /// エラー状態を保持
    Error(Error),
}

// Queryの構築
impl<V: SafeValue + 'static, M: ReadMode> Query<V, M> {
    fn new(node: QueryNode<V>) -> Self {
        Query(node, PhantomData)
    }

    /// `self` を単項演算子で包む。
    pub(crate) fn wrap_unary<O>(self, op: O) -> Self
    where
        O: UnaryOperator<V> + 'static,
    {
        match self.0 {
            QueryNode::Unary(mut ops, input) => {
                ops.push(Arc::new(op));
                Query::new(QueryNode::Unary(ops, input))
            }
            other => Query::new(QueryNode::Unary(
                vec![Arc::new(op) as Arc<dyn UnaryOperator<V>>],
                Box::new(other),
            )),
        }
    }

    /// `self` と `other` を二項演算 `op` で組み合わせる。どちらかがエラー状態なら、そのエラーを返す。
    pub(crate) fn wrap_binary<M2: ReadMode>(
        self,
        other: Query<V, M2>,
        op: impl BinaryOperator<V> + 'static,
    ) -> Query<V, M::Join<M2>> {
        let node = match (self.0, other.0) {
            (QueryNode::Error(e), _) | (_, QueryNode::Error(e)) => QueryNode::Error(e),
            (lhs, rhs) => QueryNode::Binary(Arc::new(op), Box::new(lhs), Box::new(rhs)),
        };
        Query::new(node)
    }
}

impl<S: SyncSource + 'static> From<S> for Query<S::Value, ReadSync> {
    fn from(source: S) -> Self {
        Query::new(QueryNode::Source(Arc::new(SyncBox(source))))
    }
}

impl<S: Source<Mode = ReadAsync> + 'static> From<S> for Query<S::Value, ReadAsync> {
    fn from(source: S) -> Self {
        Query::new(QueryNode::Source(Arc::new(AsyncBox(source))))
    }
}
