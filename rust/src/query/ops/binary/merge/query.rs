use super::Merge;
use crate::query::merge_policy::MergePolicy;
use crate::query::{Query, ReadMode, SafeValue};

impl<V: SafeValue + 'static, M: ReadMode> Query<V, M> {
    /// 重なる部分を `P` で解決し、片側にしかない部分はそのまま残す。
    ///
    /// 青の A と橙の B（左）を重ね合わせた例（右）。
    ///
    /// ![merge の入力と出力][query_merge]
    #[doc = doc_image!("query_merge", "rust/docs/images/query_merge.jpg")]
    pub fn merge<M2: ReadMode, P: MergePolicy<V>>(
        self,
        other: impl Into<Query<V, M2>>,
        _policy: P,
    ) -> Query<V, M::Join<M2>> {
        self.wrap_binary(other.into(), Merge::<V, P>::new(None))
    }

    #[cfg(feature = "unstable")]
    /// [`merge`](Self::merge) と同じだが、片側にしかない部分も、もう片側を `default` とみなして `P` で解決する。
    pub fn merge_with_default<M2: ReadMode, P: MergePolicy<V>>(
        self,
        other: impl Into<Query<V, M2>>,
        default: V,
        _policy: P,
    ) -> Query<V, M::Join<M2>> {
        self.wrap_binary(other.into(), Merge::<V, P>::new(Some(default)))
    }
}
