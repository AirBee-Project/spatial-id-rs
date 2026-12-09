pub(crate) mod query;

#[cfg(test)]
mod test;

use crate::Error;
use crate::query::SafeValue;
use crate::query::ops::binary::run_binary;
use crate::query::{merge_policy::MergePolicy, query_iter::QueryIter, traits::BinaryOperator};

/// [`MergePolicy`] で重ね合わせる二項演算子。
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(
    tag = "kind",
    rename = "merge",
    deny_unknown_fields,
    bound(
        serialize = "P: crate::query::merge_policy::sealed::Named",
        deserialize = "P: crate::query::merge_policy::sealed::Named"
    )
)]
pub struct Merge<V, P> {
    #[serde(with = "crate::query::ops::json::policy")]
    policy: core::marker::PhantomData<fn() -> P>,
    #[serde(skip)]
    value: core::marker::PhantomData<fn() -> V>,
}

impl<V, P> Merge<V, P> {
    pub fn new() -> Self {
        Self {
            policy: core::marker::PhantomData,
            value: core::marker::PhantomData,
        }
    }
}

impl<V, P> Default for Merge<V, P> {
    fn default() -> Self {
        Self::new()
    }
}

impl<V: SafeValue + 'static, P> BinaryOperator<V> for Merge<V, P>
where
    P: MergePolicy<V>,
{
    fn run<'a>(
        &'a self,
        lhs: QueryIter<'a, V>,
        rhs: QueryIter<'a, V>,
    ) -> Result<QueryIter<'a, V>, Error> {
        run_binary(
            lhs,
            rhs,
            Some(core::convert::identity),
            Some(core::convert::identity),
            Some(P::resolve),
        )
    }
}
