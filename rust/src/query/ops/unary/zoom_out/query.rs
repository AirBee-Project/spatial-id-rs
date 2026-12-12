use super::ZoomOut;
use crate::ZoomLevel;
use crate::query::merge_policy::MergePolicy;
use crate::query::{Query, QueryNode};
use crate::query::{ReadMode, SafeValue};

impl<V: SafeValue + 'static, M: ReadMode> Query<V, M> {
    /// 空間3軸（F・X・Y）を指定されたズームレベルまで落とし、複数の子 FlexId を [`MergePolicy::resolve_many`] で一括マージする単項演算子。
    ///
    /// ズームレベル 21 の値（左）を、ズームレベル 19 の平均（[`Average`](crate::query::merge_policy::Average)）にまとめた例（右）。色は値の大きさを表し、赤ほど大きく、青ほど小さい。
    ///
    /// ![zoom_out_fxy の入力と出力][query_zoom_out]
    #[doc = doc_image!("query_zoom_out", "rust/docs/images/query_zoom_out.jpg")]
    pub fn zoom_out_fxy<P: MergePolicy<V>, Z: Into<u8>>(self, target_z: Z, _policy: P) -> Self {
        if matches!(self.0, QueryNode::Error(_)) {
            return self;
        }
        match ZoomLevel::new(target_z.into()) {
            Ok(v) => {
                let op = ZoomOut::<V, P>::new(v);
                self.wrap_unary(op)
            }
            Err(e) => Query::new(QueryNode::Error(e)),
        }
    }
}
