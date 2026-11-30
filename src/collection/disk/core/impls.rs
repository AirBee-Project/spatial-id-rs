use super::FlexTreeCore;
use crate::collection::format::{DiskValue, Leaves};
use crate::query::{
    CancellationToken, QueryIter, QueryStream, ReadSync, SafeValue, Source, SyncSource,
};
use crate::{Error, RangeId};
use alloc::boxed::Box;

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
        Box::pin(Leaves::stream(self.roots, targets, move |ids| async move {
            file.read_many(&ids).await
        }))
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
