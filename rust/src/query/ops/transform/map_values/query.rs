use crate::Error;
use crate::query::Query;
use crate::query::{ReadMode, SafeValue};

impl<V: SafeValue + 'static, M: ReadMode> Query<V, M> {
    /// 各値を `f` で写す。値は別の型へ写せる。
    pub fn map_values<U, F>(self, f: F) -> Query<U, M>
    where
        U: SafeValue + 'static,
        F: Fn(V) -> U + Send + Sync + 'static,
    {
        self.try_filter_map(move |_, value| Ok::<_, Error>(Some(f(value))))
    }
}
