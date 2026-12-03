use super::Difference;
use crate::query::{Query, ReadMode, SafeValue};

impl<V: SafeValue + 'static, M: ReadMode> Query<V, M> {
    /// `self` から、`other` と重なる部分を取り除く。
    ///
    /// 青の A（左）から、橙の B と重なる部分を取り除いた例（右）。
    ///
    /// ![difference の入力と出力][query_difference]
    #[doc = doc_image!("query_difference", "rust/docs/images/query_difference.jpg")]
    pub fn difference<M2: ReadMode>(self, other: impl Into<Query<V, M2>>) -> Query<V, M::Join<M2>> {
        self.wrap_binary(other.into(), Difference::<V>::new())
    }
}
