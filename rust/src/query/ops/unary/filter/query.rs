use super::Filter;
use crate::query::{Query, ReadMode, SafeValue};

impl<V: SafeValue + 'static, M: ReadMode> Query<V, M> {
    /// 各値を `f` に渡し、`true` を返した要素だけを残す。
    pub fn filter_values<F>(self, f: F) -> Self
    where
        F: Fn(&V) -> bool + Send + Sync + 'static,
    {
        self.wrap_unary(Filter::new(f))
    }
}
