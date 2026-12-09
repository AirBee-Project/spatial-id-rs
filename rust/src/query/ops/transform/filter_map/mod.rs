pub(crate) mod query;

#[cfg(test)]
mod test;

use crate::query::SafeValue;
use crate::query::cancellation::CancellationToken;
use crate::query::query_iter::{QueryIter, QueryStream};
use crate::query::{DynSource, Node};
use crate::{Error, FlexId, RangeId};
use alloc::boxed::Box;
use futures_util::{TryFutureExt, TryStreamExt, stream};

/// `inner` の各 `(FlexId, V)` を `f` で写し、`None` を返した要素を取り除く。
pub(crate) struct FilterMap<V: SafeValue + 'static, U, F> {
    inner: Node<V>,
    f: F,
    _marker: core::marker::PhantomData<fn() -> U>,
}

impl<V: SafeValue + 'static, U, F> FilterMap<V, U, F> {
    pub(crate) fn new(inner: Node<V>, f: F) -> Self {
        Self {
            inner,
            f,
            _marker: core::marker::PhantomData,
        }
    }
}

impl<V, U, F> DynSource<U> for FilterMap<V, U, F>
where
    V: SafeValue + 'static,
    U: SafeValue + 'static,
    F: Fn(FlexId, V) -> Option<U> + Send + Sync + 'static,
{
    fn read<'a>(
        &'a self,
        targets: &[RangeId],
        token: &CancellationToken,
    ) -> Result<QueryIter<'a, U>, Error> {
        Ok(self
            .inner
            .stream_validated(targets, token)?
            .filter_map_ordered(&self.f))
    }

    fn read_async<'a>(
        &'a self,
        targets: &'a [RangeId],
        token: &'a CancellationToken,
    ) -> QueryStream<'a, U> {
        let input = self.inner.stream_validated_async(targets, token);
        let mapped = input.map_ok(|input| stream::iter(input.filter_map_ordered(&self.f)));
        Box::pin(stream::once(mapped).try_flatten())
    }

    #[cfg(feature = "unstable")]
    fn is_transform(&self) -> bool {
        true
    }
}

/// `inner` の各 `(FlexId, V)` を `f` で写し、`Ok(None)` を返した要素を取り除き、[`Err`] で打ち切る。
pub(crate) struct TryFilterMap<V: SafeValue + 'static, U, F> {
    inner: Node<V>,
    f: F,
    _marker: core::marker::PhantomData<fn() -> U>,
}

impl<V: SafeValue + 'static, U, F> TryFilterMap<V, U, F> {
    pub(crate) fn new(inner: Node<V>, f: F) -> Self {
        Self {
            inner,
            f,
            _marker: core::marker::PhantomData,
        }
    }
}

impl<V, U, F> DynSource<U> for TryFilterMap<V, U, F>
where
    V: SafeValue + 'static,
    U: SafeValue + 'static,
    F: Fn(FlexId, V) -> Result<Option<U>, Error> + Send + Sync + 'static,
{
    fn read<'a>(
        &'a self,
        targets: &[RangeId],
        token: &CancellationToken,
    ) -> Result<QueryIter<'a, U>, Error> {
        Ok(self
            .inner
            .stream_validated(targets, token)?
            .try_filter_map_ordered(&self.f))
    }

    fn read_async<'a>(
        &'a self,
        targets: &'a [RangeId],
        token: &'a CancellationToken,
    ) -> QueryStream<'a, U> {
        let input = self.inner.stream_validated_async(targets, token);
        let mapped = input.map_ok(|input| stream::iter(input.try_filter_map_ordered(&self.f)));
        Box::pin(stream::once(mapped).try_flatten())
    }

    #[cfg(feature = "unstable")]
    fn is_transform(&self) -> bool {
        true
    }
}
