use super::{FlexTreeCore, leaves::Leaves};
use crate::collection::disk::DiskValue;
use crate::query::{CancellationToken, QueryIter, QueryStream, SafeValue, Source};
use crate::{Error, FlexId, RangeId};
use alloc::boxed::Box;
use futures_util::stream;

impl<V: DiskValue + SafeValue + 'static> Source for FlexTreeCore<V> {
    type Value = V;

    fn read<'a>(
        &'a self,
        targets: &[RangeId],
        _token: &CancellationToken,
    ) -> Result<QueryIter<'a, V>, Error> {
        Ok(QueryIter::new(self.get_overlapping_sync(targets)))
    }

    /// [`read`](Source::read) と同じ要素を、ページを非同期に読みながら 1 件ずつ返す。読む間、呼び出したスレッドを止めない。
    fn read_async<'a>(
        &'a self,
        targets: &'a [RangeId],
        _token: &'a CancellationToken,
    ) -> QueryStream<'a, V> {
        let targets = Self::overlap_targets(targets);
        let leaves = Leaves::new(self.roots, |region: &FlexId| {
            targets.as_ref().is_none_or(|t| t.matches(region))
        });
        let file = &self.file;
        Box::pin(stream::unfold(
            (leaves, targets),
            move |(mut leaves, targets)| async move {
                let allow = |region: &FlexId| targets.as_ref().is_none_or(|t| t.matches(region));
                let leaf = leaves
                    .next(allow, |ids| async move { file.read_many(&ids).await })
                    .await?;
                let entry = leaf
                    .and_then(|(id, value)| Ok((id, V::decode(value.as_bytes())?)))
                    .map_err(Error::from);
                if entry.is_err() {
                    leaves.stop();
                }
                Some((entry, (leaves, targets)))
            },
        ))
    }
}
