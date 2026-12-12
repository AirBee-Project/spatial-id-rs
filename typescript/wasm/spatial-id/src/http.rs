//! spatial-id の HTTP で読むコレクションを JS から使えるようにする。
//!
//! 読み出しはすべて Promise を返す。開いたコレクションは `Arc` で持ち、読み出し中の Promise と共有する。

use crate::codec::{Encode, decode, decode_intervals, encode_entries, encode_ids, to_js_error};
use crate::query::QueryNode;
use crate::value::{Failure, Value};
use futures_util::future::{FutureExt, LocalBoxFuture};
use js_sys::{Array, Float64Array, Promise, RangeError, TypeError};
use spatial_id::collection::{SpatialIdIter, http};
use spatial_id::query::{
    CancellationToken, Query as Inner, QueryStream, ReadAsync, SafeValue, Source,
};
use spatial_id::time::AllowedIntervals;
use spatial_id::{FlexId, RangeId};
use std::sync::Arc;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::future_to_promise;

/// ファイルに記録できる値のうち、JS のプリミティブで表せる型。
trait Primitive: http::DiskValue + SafeValue + Sized + 'static {
    fn into_value(self) -> Result<Value, JsValue>;

    /// 値を JS の Query の値の型に直す。整数は数値の演算に使えるよう `i64` で持つ。
    fn into_node(query: Inner<Self, ReadAsync>, failure: &Failure) -> QueryNode<ReadAsync>;

    /// `[ID の数値列, 値の配列]` を返す。
    fn encode_entries(
        entries: impl Iterator<Item = (impl Encode, Self)>,
    ) -> Result<Array, JsValue> {
        let entries = entries
            .map(|(id, value)| Ok((id, value.into_value()?)))
            .collect::<Result<Vec<_>, JsValue>>()?;
        Ok(encode_entries(entries.into_iter()))
    }
}

macro_rules! integer_primitive {
    ($($t:ty),*) => {$(
        impl Primitive for $t {
            fn into_value(self) -> Result<Value, JsValue> {
                i64::try_from(self)
                    .ok()
                    .and_then(Value::int)
                    .ok_or_else(|| RangeError::new("a value exceeds the safe integer range").into())
            }

            fn into_node(query: Inner<Self, ReadAsync>, failure: &Failure) -> QueryNode<ReadAsync> {
                let failure = failure.clone();
                QueryNode::Int(query.try_filter_map(move |_, v: $t| {
                    i64::try_from(v).map(Some).map_err(|_| {
                        failure.fail(RangeError::new("a query value exceeds the safe integer range").into())
                    })
                }))
            }
        }
    )*};
}

integer_primitive!(u8, u16, u32, u64, i8, i16, i32, i64);

impl Primitive for () {
    fn into_value(self) -> Result<Value, JsValue> {
        Ok(Value::Empty)
    }

    fn into_node(query: Inner<Self, ReadAsync>, _: &Failure) -> QueryNode<ReadAsync> {
        QueryNode::Js(query.map_values(|()| Value::Empty))
    }
}

impl Primitive for bool {
    fn into_value(self) -> Result<Value, JsValue> {
        Ok(Value::Bool(self))
    }

    fn into_node(query: Inner<Self, ReadAsync>, _: &Failure) -> QueryNode<ReadAsync> {
        QueryNode::Js(query.map_values(Value::Bool))
    }
}

impl Primitive for String {
    fn into_value(self) -> Result<Value, JsValue> {
        Ok(Value::String(Arc::from(self)))
    }

    fn into_node(query: Inner<Self, ReadAsync>, _: &Failure) -> QueryNode<ReadAsync> {
        QueryNode::Js(query.map_values(|s| Value::String(Arc::from(s))))
    }
}

/// 開いたコレクションを、JS 側のオブジェクトと共有したまま Query の入力にする。
struct Shared<S>(Arc<S>);

impl<S: Source> Source for Shared<S> {
    type Value = S::Value;
    type Mode = S::Mode;

    fn read_async<'a>(
        &'a self,
        targets: &'a [RangeId],
        token: &'a CancellationToken,
    ) -> QueryStream<'a, S::Value> {
        self.0.read_async(targets, token)
    }
}

/// 値の型を消した [`http::SpatialIdMap`]。値の型はファイルを開くときにしか決まらない。
///
/// 返す Future が `'static` になるよう、`Arc` で受け取る。
trait RemoteMap {
    fn fetch(
        self: Arc<Self>,
        id: RangeId,
        overlapping: bool,
    ) -> LocalBoxFuture<'static, Result<Array, JsValue>>;

    fn fetch_time_ranges(
        self: Arc<Self>,
        intervals: Option<AllowedIntervals>,
        flat: bool,
    ) -> LocalBoxFuture<'static, Result<Array, JsValue>>;

    fn fetch_count(self: Arc<Self>) -> LocalBoxFuture<'static, Result<usize, JsValue>>;

    fn is_empty(&self) -> bool;

    fn node(self: Arc<Self>, failure: &Failure) -> QueryNode<ReadAsync>;
}

impl<V: Primitive> RemoteMap for http::SpatialIdMap<V> {
    fn fetch(
        self: Arc<Self>,
        id: RangeId,
        overlapping: bool,
    ) -> LocalBoxFuture<'static, Result<Array, JsValue>> {
        async move {
            let found = if overlapping {
                self.get_overlapping(id).await
            } else {
                self.get(id).await
            }
            .map_err(to_js_error)?;
            V::encode_entries(found.flex_ids())
        }
        .boxed_local()
    }

    fn fetch_time_ranges(
        self: Arc<Self>,
        intervals: Option<AllowedIntervals>,
        flat: bool,
    ) -> LocalBoxFuture<'static, Result<Array, JsValue>> {
        async move {
            let intervals = intervals.as_ref();
            if flat {
                V::encode_entries(self.flat_single_ids(intervals).await.map_err(to_js_error)?)
            } else {
                V::encode_entries(
                    self.reconstructed_time_ranges(intervals)
                        .await
                        .map_err(to_js_error)?,
                )
            }
        }
        .boxed_local()
    }

    fn fetch_count(self: Arc<Self>) -> LocalBoxFuture<'static, Result<usize, JsValue>> {
        async move { Ok(self.count().await.map_err(to_js_error)?) }.boxed_local()
    }

    fn is_empty(&self) -> bool {
        http::SpatialIdMap::is_empty(self)
    }

    fn node(self: Arc<Self>, failure: &Failure) -> QueryNode<ReadAsync> {
        V::into_node(Shared(self).query(), failure)
    }
}

/// 値は開くときに指定した型で読み、JS のプリミティブで返す。
#[wasm_bindgen]
pub struct HttpSpatialIdMap(Arc<dyn RemoteMap>);

impl HttpSpatialIdMap {
    pub(crate) fn node(&self, failure: &Failure) -> QueryNode<ReadAsync> {
        self.0.clone().node(failure)
    }

    fn fetch(&self, id: &[f64], overlapping: bool) -> Result<Promise, JsError> {
        let entries = self.0.clone().fetch(decode(id)?, overlapping);
        Ok(future_to_promise(entries.map(|r| r.map(JsValue::from))))
    }

    fn fetch_time_ranges(
        &self,
        allowed_intervals: Option<Vec<f64>>,
        flat: bool,
    ) -> Result<Promise, JsError> {
        let intervals = decode_intervals(allowed_intervals)?;
        let entries = self.0.clone().fetch_time_ranges(intervals, flat);
        Ok(future_to_promise(entries.map(|r| r.map(JsValue::from))))
    }
}

#[wasm_bindgen]
impl HttpSpatialIdMap {
    /// `valueType` はファイルに記録した値の型名（`empty`、`uint8`〜`uint64`、`int8`〜`int64`、`boolean`、`string`）。
    pub async fn open(url: String, value_type: String) -> Result<HttpSpatialIdMap, JsValue> {
        async fn open<V: Primitive>(url: String) -> Result<Arc<dyn RemoteMap>, JsValue> {
            let map = http::SpatialIdMap::<V>::open(url)
                .await
                .map_err(to_js_error)?;
            Ok(Arc::new(map))
        }
        let inner = match value_type.as_str() {
            "empty" => open::<()>(url).await,
            "uint8" => open::<u8>(url).await,
            "uint16" => open::<u16>(url).await,
            "uint32" => open::<u32>(url).await,
            "uint64" => open::<u64>(url).await,
            "int8" => open::<i8>(url).await,
            "int16" => open::<i16>(url).await,
            "int32" => open::<i32>(url).await,
            "int64" => open::<i64>(url).await,
            "boolean" => open::<bool>(url).await,
            "string" => open::<String>(url).await,
            _ => Err(TypeError::new(&format!("unknown value type: {value_type}")).into()),
        }?;
        Ok(Self(inner))
    }

    #[wasm_bindgen(unchecked_return_type = "Promise<[Float64Array, unknown[]]>")]
    pub fn get(&self, id: &[f64]) -> Result<Promise, JsError> {
        self.fetch(id, false)
    }

    #[wasm_bindgen(
        js_name = getOverlapping,
        unchecked_return_type = "Promise<[Float64Array, unknown[]]>"
    )]
    pub fn get_overlapping(&self, id: &[f64]) -> Result<Promise, JsError> {
        self.fetch(id, true)
    }

    #[wasm_bindgen(
        js_name = reconstructedTimeRanges,
        unchecked_return_type = "Promise<[Float64Array, unknown[]]>"
    )]
    pub fn reconstructed_time_ranges(
        &self,
        allowed_intervals: Option<Vec<f64>>,
    ) -> Result<Promise, JsError> {
        self.fetch_time_ranges(allowed_intervals, false)
    }

    #[wasm_bindgen(
        js_name = flatSingleIds,
        unchecked_return_type = "Promise<[Float64Array, unknown[]]>"
    )]
    pub fn flat_single_ids(&self, allowed_intervals: Option<Vec<f64>>) -> Result<Promise, JsError> {
        self.fetch_time_ranges(allowed_intervals, true)
    }

    #[wasm_bindgen(unchecked_return_type = "Promise<number>")]
    pub fn count(&self) -> Promise {
        let count = self.0.clone().fetch_count();
        future_to_promise(count.map(|r| r.map(|n| JsValue::from(n as f64))))
    }

    #[wasm_bindgen(js_name = isEmpty)]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

#[wasm_bindgen]
pub struct HttpSpatialIdSet(Arc<http::SpatialIdSet>);

impl HttpSpatialIdSet {
    fn encode(found: SpatialIdIter<impl Iterator<Item = FlexId>>) -> Float64Array {
        Float64Array::from(encode_ids(found.flex_ids()).as_slice())
    }

    fn fetch(&self, id: &[f64], overlapping: bool) -> Result<Promise, JsError> {
        let (set, id) = (self.0.clone(), decode(id)?);
        Ok(future_to_promise(async move {
            let ids = if overlapping {
                Self::encode(set.get_overlapping(id).await.map_err(to_js_error)?)
            } else {
                Self::encode(set.get(id).await.map_err(to_js_error)?)
            };
            Ok(ids.into())
        }))
    }
}

#[wasm_bindgen]
impl HttpSpatialIdSet {
    pub async fn open(url: String) -> Result<HttpSpatialIdSet, JsValue> {
        let set = http::SpatialIdSet::open(url).await.map_err(to_js_error)?;
        Ok(Self(Arc::new(set)))
    }

    #[wasm_bindgen(unchecked_return_type = "Promise<Float64Array>")]
    pub fn get(&self, id: &[f64]) -> Result<Promise, JsError> {
        self.fetch(id, false)
    }

    #[wasm_bindgen(js_name = getOverlapping, unchecked_return_type = "Promise<Float64Array>")]
    pub fn get_overlapping(&self, id: &[f64]) -> Result<Promise, JsError> {
        self.fetch(id, true)
    }

    #[wasm_bindgen(
        js_name = reconstructedTimeRanges,
        unchecked_return_type = "Promise<Float64Array>"
    )]
    pub fn reconstructed_time_ranges(
        &self,
        allowed_intervals: Option<Vec<f64>>,
    ) -> Result<Promise, JsError> {
        let (set, intervals) = (self.0.clone(), decode_intervals(allowed_intervals)?);
        Ok(future_to_promise(async move {
            let ranges = set
                .reconstructed_time_ranges(intervals.as_ref())
                .await
                .map_err(to_js_error)?;
            Ok(Float64Array::from(encode_ids(ranges).as_slice()).into())
        }))
    }

    #[wasm_bindgen(js_name = flatSingleIds, unchecked_return_type = "Promise<Float64Array>")]
    pub fn flat_single_ids(&self, allowed_intervals: Option<Vec<f64>>) -> Result<Promise, JsError> {
        let (set, intervals) = (self.0.clone(), decode_intervals(allowed_intervals)?);
        Ok(future_to_promise(async move {
            let ids = set
                .flat_single_ids(intervals.as_ref())
                .await
                .map_err(to_js_error)?;
            Ok(Float64Array::from(encode_ids(ids).as_slice()).into())
        }))
    }

    #[wasm_bindgen(unchecked_return_type = "Promise<number>")]
    pub fn count(&self) -> Promise {
        let set = self.0.clone();
        future_to_promise(async move {
            let n = set.count().await.map_err(to_js_error)?;
            Ok(JsValue::from(n as f64))
        })
    }

    #[wasm_bindgen(js_name = isEmpty)]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}
