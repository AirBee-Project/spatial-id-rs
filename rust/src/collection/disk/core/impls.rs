use super::FlexTreeCore;
use crate::collection::format::{DiskValue, Leaves};
use crate::query::{
    CancellationToken, QueryIter, QueryStream, ReadSync, SafeValue, Source, SyncSource,
};
use crate::{Error, RangeId};
use alloc::boxed::Box;
use futures_util::{StreamExt, stream};

impl<V: DiskValue + SafeValue + 'static> Source for FlexTreeCore<V> {
    type Value = V;
    type Mode = ReadSync;

    /// [`read`](SyncSource::read) と同じ要素を、ページを非同期に読みながら 1 件ずつ返す。読む間、呼び出したスレッドを止めない。
    fn read_async<'a>(
        &'a self,
        targets: &'a [RangeId],
        _token: &'a CancellationToken,
    ) -> QueryStream<'a, V> {
        let file = &self.file;
        let read = move |ids: Vec<_>| async move { file.read_many(&ids).await };
        Box::pin(
            stream::once(self.read_roots()).flat_map(move |roots| match roots {
                Ok(roots) => Leaves::stream(roots, targets, read).left_stream(),
                Err(err) => stream::once(async move { Err(err.into()) }).right_stream(),
            }),
        )
    }

    /// UTF-8 にできないパスは JSON に書けないので、場所を持たない入力源として扱う。
    fn location(&self) -> Option<crate::query::plan::Location> {
        self.path
            .to_str()
            .map(|path| crate::query::plan::Location::File(path.into()))
    }
}

impl<V: DiskValue + SafeValue + 'static> SyncSource for FlexTreeCore<V> {
    fn read<'a>(
        &'a self,
        targets: &[RangeId],
        _token: &CancellationToken,
    ) -> Result<QueryIter<'a, V>, Error> {
        Ok(QueryIter::new(self.get_overlapping_sync(targets)))
    }
}
