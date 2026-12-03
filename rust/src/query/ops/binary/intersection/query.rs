use super::Intersection;
use crate::query::{Query, ReadMode, SafeValue};

impl<V: SafeValue + 'static, M: ReadMode> Query<V, M> {
    /// `self` と `other` の両方にある部分だけを残す。
    ///
    /// 青の A と橙の B（左）から、重なる部分だけを残した例（右）。
    ///
    /// ![intersection の入力と出力][query_intersection]
    #[doc = doc_image!("query_intersection", "rust/docs/images/query_intersection.jpg")]
    pub fn intersection<M2: ReadMode>(
        self,
        other: impl Into<Query<V, M2>>,
    ) -> Query<V, M::Join<M2>> {
        self.wrap_binary(other.into(), Intersection::<V>::new())
    }
}
