//! [`SpatialIdMap`](crate::collection::mem::SpatialIdMap) などのデータを組み合わせて変換する [`Query`]。

mod cancellation;
mod execution;
pub mod merge_policy;
pub(crate) mod ops;
#[cfg(feature = "unstable")]
pub mod plan;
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
pub struct Query<V: SafeValue + 'static, M: ReadMode = ReadSync>(Node<V>, PhantomData<fn() -> M>);

/// 子の読み方は親の `M` に含まれるので、子は読み方を区別せずに持つ。
///
/// 演算子と入力源は [`Arc`] で持ち、`QueryPlan` にするときに木を複製できるようにする。
#[derive(Clone)]
pub(crate) enum Node<V: SafeValue + 'static> {
    /// 演算の起点と、`named` で付けた名前。名前は JSON に書き出すときに入力源を指すのに使う
    Source(
        Arc<dyn DynSource<V>>,
        #[cfg_attr(not(feature = "unstable"), allow(dead_code))] Option<Arc<str>>,
    ),

    /// 連続した単項演算子
    Unary(Vec<Arc<dyn UnaryOperator<V>>>, Box<Node<V>>),

    /// 二項演算
    Binary(Arc<dyn BinaryOperator<V>>, Box<Node<V>>, Box<Node<V>>),

    /// エラー状態を保持
    Error(Error),
}

// Queryの構築
impl<V: SafeValue + 'static, M: ReadMode> Query<V, M> {
    fn new(node: Node<V>) -> Self {
        Query(node, PhantomData)
    }

    /// `self` を単項演算子で包む。
    pub(crate) fn wrap_unary<O>(self, op: O) -> Self
    where
        O: UnaryOperator<V> + 'static,
    {
        match self.0 {
            Node::Unary(mut ops, input) => {
                ops.push(Arc::new(op));
                Query::new(Node::Unary(ops, input))
            }
            other => Query::new(Node::Unary(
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
            (Node::Error(e), _) | (_, Node::Error(e)) => Node::Error(e),
            (lhs, rhs) => Node::Binary(Arc::new(op), Box::new(lhs), Box::new(rhs)),
        };
        Query::new(node)
    }
}

impl<S: SyncSource + 'static> From<S> for Query<S::Value, ReadSync> {
    fn from(source: S) -> Self {
        Query::new(Node::Source(Arc::new(SyncBox(source)), None))
    }
}

impl<S: Source<Mode = ReadAsync> + 'static> From<S> for Query<S::Value, ReadAsync> {
    fn from(source: S) -> Self {
        Query::new(Node::Source(Arc::new(AsyncBox(source)), None))
    }
}
