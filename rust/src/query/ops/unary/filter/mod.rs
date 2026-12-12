pub(crate) mod query;

use crate::query::{SafeValue, query_iter::QueryIter, traits::UnaryOperator};
use crate::{Error, RangeId};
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

impl<V, F> UnaryOperator<V> for Filter<F>
where
    V: SafeValue + 'static,
    F: Fn(&V) -> bool + Send + Sync + 'static,
{
    fn validate(&self) -> Result<(), Error> {
        Ok(())
    }

    fn run<'a>(&'a self, input: QueryIter<'a, V>) -> Result<QueryIter<'a, V>, Error> {
        Ok(QueryIter::new(input.filter(move |item| match item {
            Ok((_, value)) => (self.f)(value),
            Err(_) => true,
        })))
    }

    fn reverse_target(&self, bounds: RangeId, out: &mut Vec<RangeId>) {
        out.push(bounds);
    }
}
