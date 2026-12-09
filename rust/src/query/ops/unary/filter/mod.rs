pub(crate) mod query;

use crate::query::{SafeValue, query_iter::QueryIter, traits::UnaryOperator};
use crate::{Error, FlexId, RangeId};
use alloc::vec::Vec;

/// 条件に一致する要素だけを残す単項演算子。
pub(crate) struct Filter<F> {
    f: F,
}

impl<F> Filter<F> {
    pub(crate) fn new(f: F) -> Self {
        Self { f }
    }
}

/// 関数は JSON に書けないので、書き出そうとしたらエラーにする。
impl<F> serde::Serialize for Filter<F> {
    fn serialize<S: serde::Serializer>(&self, _: S) -> Result<S::Ok, S::Error> {
        Err(serde::ser::Error::custom(
            "関数を受け取る演算は書き出せない",
        ))
    }
}

impl<V, F> UnaryOperator<V> for Filter<F>
where
    V: SafeValue + 'static,
    F: Fn(FlexId, &V) -> bool + Send + Sync + 'static,
{
    fn validate(&self) -> Result<(), Error> {
        Ok(())
    }

    fn run<'a>(&'a self, input: QueryIter<'a, V>) -> Result<QueryIter<'a, V>, Error> {
        Ok(QueryIter::new(input.filter(move |item| match item {
            Ok((id, value)) => (self.f)(*id, value),
            Err(_) => true,
        })))
    }

    fn reverse_target(&self, bounds: RangeId, out: &mut Vec<RangeId>) {
        out.push(bounds);
    }
}
