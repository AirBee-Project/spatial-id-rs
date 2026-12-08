use crate::codec::{decode, decode_intervals, encode_entries};
use crate::set::SpatialIdSet;
use crate::value::Value;
use js_sys::Array;
use spatial_id::collection::mem::SpatialIdMap as Map;
use wasm_bindgen::prelude::*;

/// 値は JS のプリミティブ（`number | string | boolean | null | undefined`）を保持し、JS の `===` で比べる。
#[wasm_bindgen]
#[derive(Default)]
pub struct SpatialIdMap(pub(crate) Map<Value>);

#[wasm_bindgen]
impl SpatialIdMap {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self::default()
    }

    #[wasm_bindgen(js_name = fromSet)]
    pub fn from_set(set: &SpatialIdSet) -> SpatialIdMap {
        Self(
            set.0
                .iter()
                .flex_ids()
                .map(|id| (id, Value::Undefined))
                .collect(),
        )
    }

    pub fn insert(
        &mut self,
        id: &[f64],
        #[wasm_bindgen(unchecked_param_type = "unknown")] value: JsValue,
    ) -> Result<(), JsValue> {
        self.0.insert(decode(id)?, Value::try_from(&value)?);
        Ok(())
    }

    /// 取得系は `[FlexId の数値列, 値の配列]` を返す。`RangeId` と `SingleId` への変換は TS 側で行う。
    #[wasm_bindgen(unchecked_return_type = "[Float64Array, unknown[]]")]
    pub fn get(&self, id: &[f64]) -> Result<Array, JsError> {
        Ok(encode_entries(self.0.get(decode(id)?).flex_ids()))
    }

    #[wasm_bindgen(unchecked_return_type = "[Float64Array, unknown[]]")]
    pub fn remove(&mut self, id: &[f64]) -> Result<Array, JsError> {
        Ok(encode_entries(self.0.remove(decode(id)?).flex_ids()))
    }

    #[wasm_bindgen(js_name = getOverlapping, unchecked_return_type = "[Float64Array, unknown[]]")]
    pub fn get_overlapping(&self, id: &[f64]) -> Result<Array, JsError> {
        Ok(encode_entries(
            self.0.get_overlapping(decode(id)?).flex_ids(),
        ))
    }

    #[wasm_bindgen(
        js_name = removeOverlapping,
        unchecked_return_type = "[Float64Array, unknown[]]"
    )]
    pub fn remove_overlapping(&mut self, id: &[f64]) -> Result<Array, JsError> {
        Ok(encode_entries(
            self.0.remove_overlapping(decode(id)?).flex_ids(),
        ))
    }

    #[wasm_bindgen(
        js_name = spatialFaceNeighbors,
        unchecked_return_type = "[Float64Array, unknown[]]"
    )]
    pub fn spatial_face_neighbors(&self, id: &[f64]) -> Result<Array, JsError> {
        Ok(encode_entries(
            self.0.spatial_face_neighbors(decode(id)?).flex_ids(),
        ))
    }

    #[wasm_bindgen(
        js_name = reconstructedTimeRanges,
        unchecked_return_type = "[Float64Array, unknown[]]"
    )]
    pub fn reconstructed_time_ranges(
        &self,
        allowed_intervals: Option<Vec<f64>>,
    ) -> Result<Array, JsError> {
        let allowed_intervals = decode_intervals(allowed_intervals)?;
        Ok(encode_entries(
            self.0.reconstructed_time_ranges(allowed_intervals.as_ref()),
        ))
    }

    #[wasm_bindgen(js_name = flatSingleIds, unchecked_return_type = "[Float64Array, unknown[]]")]
    pub fn flat_single_ids(&self, allowed_intervals: Option<Vec<f64>>) -> Result<Array, JsError> {
        let allowed_intervals = decode_intervals(allowed_intervals)?;
        Ok(encode_entries(
            self.0.flat_single_ids(allowed_intervals.as_ref()),
        ))
    }

    pub fn union(&self, other: &SpatialIdMap) -> SpatialIdMap {
        Self(self.0.union(&other.0))
    }

    pub fn intersection(&self, other: &SpatialIdMap) -> SpatialIdMap {
        Self(self.0.intersection(&other.0))
    }

    pub fn difference(&self, other: &SpatialIdMap) -> SpatialIdMap {
        Self(self.0.difference(&other.0))
    }

    pub fn count(&self) -> usize {
        self.0.count()
    }

    #[wasm_bindgen(js_name = isEmpty)]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }

    #[wasm_bindgen(unchecked_return_type = "[Float64Array, unknown[]]")]
    pub fn entries(&self) -> Array {
        encode_entries(self.0.iter().flex_ids())
    }
}
