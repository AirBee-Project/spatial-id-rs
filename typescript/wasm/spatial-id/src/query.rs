//! spatial-id-rs の `Query` を JS から組み立てて評価する。
//!
//! JS は演算を後置記法で積む（入力を積んでから演算を呼ぶ）。評価するメソッドは自身を消費するので、
//! 1つの [`Query`] は1回だけ評価できる。
//!
//! HTTP のコレクションを入力に含む Query は [`ReadAsync`] になり、`getAsync` などの非同期のメソッドでしか評価できない。
//!
//! 値はプリミティブ（[`Value`]）で持ち、数値の演算の手前でだけ `i64` に直す。
//! spatial-id-rs の数値の演算は `Ord` や `TryFrom<u64>` を求め、`f64` では使えないためである。

use crate::codec::{Encode, decode_all, encode_entries};
use crate::http::{HttpSpatialIdMap, HttpSpatialIdSet};
use crate::map::SpatialIdMap;
use crate::set::SpatialIdSet;
use crate::value::{Failure, Local, Value};
use futures_util::TryStreamExt;
use js_sys::{Array, Float64Array, Function, RangeError, TypeError};
use spatial_id::query::merge_policy::{
    Average, KeepExisting, Max, Min, Overwrite, SaturatingSub, Sum,
};
use spatial_id::query::{
    CancellationToken, FalloffPattern, Query as Inner, QueryError, QueryOutput, ReadAsync,
    ReadMode, ReadSync, SafeValue, Source,
};
use spatial_id::{FlexId, RangeId, Side};
use wasm_bindgen::prelude::*;
use web_sys::AbortSignal;

/// 値の型ごとの Query。`M` は読み方。
pub(crate) enum Node<M: ReadMode> {
    Js(Inner<Value, M>),
    Int(Inner<i64, M>),
}

impl<M: ReadMode> Node<M> {
    fn validate(&self) -> Result<(), spatial_id::Error> {
        match self {
            Self::Js(q) => q.validate(),
            Self::Int(q) => q.validate(),
        }
    }
}

/// スタックに積む Query。読み方は型引数でしか区別できないので、読み方ごとに分けて持つ。
enum Entry {
    Sync(Node<ReadSync>),
    Async(Node<ReadAsync>),
}

/// `$entry` の読み方を保ったまま、中の [`Node`] を `$n` に束縛して `$body` の [`Node`] に変える。
macro_rules! each_mode {
    ($entry:expr, $n:ident => $body:expr) => {
        match $entry {
            Entry::Sync($n) => Entry::Sync($body),
            Entry::Async($n) => Entry::Async($body),
        }
    };
}

/// `$entry` の中の [`Node`] を `$n` に束縛して `$body` を評価する。
macro_rules! with_mode {
    ($entry:expr, $n:ident => $body:expr) => {
        match $entry {
            Entry::Sync($n) => $body,
            Entry::Async($n) => $body,
        }
    };
}

/// 2つの [`Entry`] を `$l` と `$r` に束縛し、`$body` の [`Node`] にする。どちらかが非同期なら結果も非同期になる。
macro_rules! join_modes {
    ($lhs:expr, $rhs:expr, ($l:ident, $r:ident) => $body:expr) => {
        match ($lhs, $rhs) {
            (Entry::Sync($l), Entry::Sync($r)) => Entry::Sync($body),
            (Entry::Sync($l), Entry::Async($r)) => Entry::Async($body),
            (Entry::Async($l), Entry::Sync($r)) => Entry::Async($body),
            (Entry::Async($l), Entry::Async($r)) => Entry::Async($body),
        }
    };
}

/// `AbortSignal` の中断を [`CancellationToken`] に伝える。落とすとリスナーを外す。
struct Abort {
    token: CancellationToken,
    listener: Option<(AbortSignal, Closure<dyn FnMut()>)>,
}

impl Abort {
    fn new(signal: Option<AbortSignal>) -> Result<Self, JsValue> {
        let token = CancellationToken::new();
        let Some(signal) = signal else {
            return Ok(Self {
                token,
                listener: None,
            });
        };
        if signal.aborted() {
            token.cancel();
        }
        let cancel = token.clone();
        let listener = Closure::<dyn FnMut()>::new(move || cancel.cancel());
        signal.add_event_listener_with_callback("abort", listener.as_ref().unchecked_ref())?;
        Ok(Self {
            token,
            listener: Some((signal, listener)),
        })
    }

    /// 中断で評価を打ち切ったときは、`AbortSignal.reason` を返す。
    fn reason(&self, error: &spatial_id::Error) -> Option<JsValue> {
        let (signal, _) = self.listener.as_ref()?;
        matches!(error, spatial_id::Error::Query(QueryError::Cancelled)).then(|| signal.reason())
    }
}

impl Drop for Abort {
    fn drop(&mut self) {
        if let Some((signal, listener)) = &self.listener {
            let _ = signal
                .remove_event_listener_with_callback("abort", listener.as_ref().unchecked_ref());
        }
    }
}

#[derive(Clone, Copy)]
enum Policy {
    Overwrite,
    KeepExisting,
    Sum,
    Max,
    Min,
    Average,
    SaturatingSub,
}

impl Policy {
    fn decode(code: u8) -> Result<Self, JsError> {
        Ok(match code {
            0 => Self::Overwrite,
            1 => Self::KeepExisting,
            2 => Self::Sum,
            3 => Self::Max,
            4 => Self::Min,
            5 => Self::Average,
            6 => Self::SaturatingSub,
            _ => return Err(JsError::new("unknown merge policy")),
        })
    }

    fn numeric(self) -> bool {
        !matches!(self, Self::Overwrite | Self::KeepExisting)
    }
}

/// 値の型を問わない規則を `$p` に束縛して `$body` を評価する。
macro_rules! any_policy {
    ($policy:expr, $p:ident => $body:expr) => {
        match $policy {
            Policy::Overwrite => {
                let $p = Overwrite;
                $body
            }
            Policy::KeepExisting => {
                let $p = KeepExisting;
                $body
            }
            _ => unreachable!("数値の規則は Int に直してから使う"),
        }
    };
}

/// すべての規則を `$p` に束縛して `$body` を評価する。
macro_rules! int_policy {
    ($policy:expr, $p:ident => $body:expr) => {
        match $policy {
            Policy::Overwrite => {
                let $p = Overwrite;
                $body
            }
            Policy::KeepExisting => {
                let $p = KeepExisting;
                $body
            }
            Policy::Sum => {
                let $p = Sum;
                $body
            }
            Policy::Max => {
                let $p = Max;
                $body
            }
            Policy::Min => {
                let $p = Min;
                $body
            }
            Policy::Average => {
                let $p = Average;
                $body
            }
            Policy::SaturatingSub => {
                let $p = SaturatingSub;
                $body
            }
        }
    };
}

fn integer<T: TryFrom<i64>>(value: f64, name: &str) -> Result<T, JsError> {
    let n =
        (value.fract() == 0.0 && value.abs() <= Value::MAX_SAFE_INTEGER).then_some(value as i64);
    n.and_then(|n| T::try_from(n).ok())
        .ok_or_else(|| JsError::new(&format!("{name} is out of range: {value}")))
}

fn safe_integer(value: &Value) -> Option<i64> {
    match *value {
        Value::Number(n) if n.fract() == 0.0 && n.abs() <= Value::MAX_SAFE_INTEGER => {
            Some(n as i64)
        }
        _ => None,
    }
}

fn falloff_pattern(code: u8) -> Result<FalloffPattern, JsError> {
    Ok(match code {
        0 => FalloffPattern::Linear,
        1 => FalloffPattern::QuadraticIn,
        2 => FalloffPattern::QuadraticOut,
        _ => return Err(JsError::new("unknown falloff pattern")),
    })
}

fn side(code: Option<u8>) -> Result<Option<Side>, JsError> {
    Ok(match code {
        None => None,
        Some(0) => Some(Side::Lower),
        Some(1) => Some(Side::Upper),
        Some(_) => return Err(JsError::new("unknown direction")),
    })
}

fn encode_flex_id(id: FlexId) -> Float64Array {
    let mut out = Vec::with_capacity(8);
    id.encode(&mut out);
    Float64Array::from(out.as_slice())
}

#[wasm_bindgen]
#[derive(Default)]
pub struct Query {
    stack: Vec<Entry>,
    failure: Failure,
}

impl Query {
    fn pop(&mut self) -> Result<Entry, JsError> {
        self.stack
            .pop()
            .ok_or_else(|| JsError::new("the query has no input"))
    }

    fn single(&mut self) -> Result<Entry, JsError> {
        let node = self.pop()?;
        if !self.stack.is_empty() {
            return Err(JsError::new("the query has unused inputs"));
        }
        Ok(node)
    }

    /// 同期でしか評価できないメソッドに渡された Query を取り出す。
    fn single_sync(&mut self) -> Result<Node<ReadSync>, JsError> {
        match self.single()? {
            Entry::Sync(node) => Ok(node),
            Entry::Async(_) => Err(JsError::new(
                "the query reads an HTTP collection and can only be evaluated asynchronously",
            )),
        }
    }

    fn to_int<M: ReadMode>(&self, node: Node<M>) -> Inner<i64, M> {
        match node {
            Node::Int(q) => q,
            Node::Js(q) => {
                let failure = self.failure.clone();
                q.try_filter_map_values(move |v: Value| {
                    safe_integer(&v).map(Some).ok_or_else(|| {
                        failure.fail(
                            TypeError::new("a numeric query value must be a safe integer").into(),
                        )
                    })
                })
            }
        }
    }

    fn to_js<M: ReadMode>(&self, node: Node<M>) -> Inner<Value, M> {
        match node {
            Node::Js(q) => q,
            Node::Int(q) => {
                let failure = self.failure.clone();
                q.try_filter_map_values(move |n: i64| {
                    let f = n as f64;
                    if f.abs() > Value::MAX_SAFE_INTEGER {
                        return Err(failure.fail(
                            RangeError::new("a query value exceeds the safe integer range").into(),
                        ));
                    }
                    Ok(Some(Value::Number(f)))
                })
            }
        }
    }

    fn pop_for(&mut self, policy: Policy) -> Result<Entry, JsError> {
        let entry = self.pop()?;
        Ok(if policy.numeric() {
            each_mode!(entry, n => Node::Int(self.to_int(n)))
        } else {
            entry
        })
    }

    fn merge_nodes<M1: ReadMode, M2: ReadMode>(
        &self,
        policy: Policy,
        lhs: Node<M1>,
        rhs: Node<M2>,
    ) -> Node<M1::Join<M2>> {
        if policy.numeric() || matches!((&lhs, &rhs), (Node::Int(_), Node::Int(_))) {
            let (lhs, rhs) = (self.to_int(lhs), self.to_int(rhs));
            Node::Int(int_policy!(policy, p => lhs.merge(rhs, p)))
        } else {
            let (lhs, rhs) = (self.to_js(lhs), self.to_js(rhs));
            Node::Js(any_policy!(policy, p => lhs.merge(rhs, p)))
        }
    }

    fn binary_nodes<M1: ReadMode, M2: ReadMode>(
        kind: u8,
        lhs: Node<M1>,
        rhs: Node<M2>,
    ) -> Result<Node<M1::Join<M2>>, JsError> {
        macro_rules! apply {
            ($lhs:expr, $rhs:expr) => {
                match kind {
                    0 => $lhs.intersection($rhs),
                    1 => $lhs.difference($rhs),
                    _ => return Err(JsError::new("unknown binary operator")),
                }
            };
        }
        Ok(match (lhs, rhs) {
            (Node::Js(l), Node::Js(r)) => Node::Js(apply!(l, r)),
            (Node::Int(l), Node::Int(r)) => Node::Int(apply!(l, r)),
            (Node::Js(l), Node::Int(r)) => Node::Js(apply!(l, r.map_values(|_| Value::Undefined))),
            (Node::Int(l), Node::Js(r)) => Node::Int(apply!(l, r.map_values(|_| 0i64))),
        })
    }

    fn targets(targets: Option<Vec<f64>>) -> Result<Vec<RangeId>, JsError> {
        match targets {
            Some(ids) => decode_all(&ids),
            None => Ok(vec![RangeId::WHOLE]),
        }
    }

    fn output<'a, V: SafeValue + 'static, M: ReadMode>(
        query: &'a Inner<V, M>,
        targets: Vec<RangeId>,
        overlapping: bool,
        token: &CancellationToken,
    ) -> QueryOutput<'a, V, M> {
        if overlapping {
            query.get_overlapping_cancellable(targets, token)
        } else {
            query.get_cancellable(targets, token)
        }
    }

    /// 評価中に覚えた JS 側の失敗があればそれを、なければ評価の結果を返す。
    fn finish<T>(&self, result: Result<T, spatial_id::Error>) -> Result<T, JsValue> {
        if let Some(error) = self.failure.take() {
            return Err(error);
        }
        result.map_err(|e| JsError::new(&e.to_string()).into())
    }

    /// [`finish`](Self::finish) と同じだが、中断で打ち切ったときは `AbortSignal.reason` を返す。
    fn finish_abortable<T>(
        &self,
        result: Result<T, spatial_id::Error>,
        abort: &Abort,
    ) -> Result<T, JsValue> {
        if let Some(error) = self.failure.take() {
            return Err(error);
        }
        result.map_err(|e| {
            abort
                .reason(&e)
                .unwrap_or_else(|| JsError::new(&e.to_string()).into())
        })
    }

    fn transform_node<M: ReadMode>(
        &self,
        node: Node<M>,
        kind: u8,
        with_id: bool,
        f: Function,
    ) -> Result<Node<M>, JsError> {
        let q = self.to_js(node);
        let failure = self.failure.clone();
        let f = Local::new(f);
        let call = move |id: FlexId, value: &Value| -> Result<JsValue, JsValue> {
            let js = value.to_js();
            if with_id {
                f.get().call2(&JsValue::UNDEFINED, &encode_flex_id(id), &js)
            } else {
                f.get().call1(&JsValue::UNDEFINED, &js)
            }
        };
        Ok(Node::Js(match kind {
            0 => q.try_filter_map(move |id, value| {
                call(id, &value)
                    .map(|r| r.is_truthy().then_some(value))
                    .map_err(|e| failure.fail(e))
            }),
            1 => q.try_filter_map(move |id, value| {
                call(id, &value)
                    .and_then(|v| Value::try_from(&v))
                    .map(Some)
                    .map_err(|e| failure.fail(e))
            }),
            2 => q.try_filter_map(move |id, value| {
                call(id, &value)
                    .and_then(|v| {
                        if v.is_undefined() {
                            Ok(None)
                        } else {
                            Value::try_from(&v).map(Some)
                        }
                    })
                    .map_err(|e| failure.fail(e))
            }),
            _ => return Err(JsError::new("unknown transform")),
        }))
    }
}

#[wasm_bindgen]
impl Query {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self::default()
    }

    #[wasm_bindgen(js_name = pushMap)]
    pub fn push_map(&mut self, map: &SpatialIdMap) {
        // 木の節は参照カウントで共有されるので、複製は根だけで済む
        self.stack
            .push(Entry::Sync(Node::Js(map.0.clone().query())));
    }

    #[wasm_bindgen(js_name = pushHttpMap)]
    pub fn push_http_map(&mut self, map: &HttpSpatialIdMap) {
        self.stack.push(Entry::Async(map.node(&self.failure)));
    }

    #[wasm_bindgen(js_name = pushHttpSet)]
    pub fn push_http_set(&mut self, set: &HttpSpatialIdSet) {
        self.stack.push(Entry::Async(Node::Js(
            set.query().map_values(|()| Value::Undefined),
        )));
    }

    #[wasm_bindgen(js_name = pushSet)]
    pub fn push_set(&mut self, set: &SpatialIdSet) {
        self.stack.push(Entry::Sync(Node::Js(
            set.0.clone().query().map_values(|()| Value::Undefined),
        )));
    }

    pub fn shift(&mut self, z: f64, f: f64, x: f64, y: f64) -> Result<(), JsError> {
        let z: u8 = integer(z, "z")?;
        let (f, x, y): (i32, i32, i32) = (integer(f, "f")?, integer(x, "x")?, integer(y, "y")?);
        let entry = each_mode!(self.pop()?, n => match n {
            Node::Js(q) => Node::Js(q.shift_fxy(z, f, x, y)),
            Node::Int(q) => Node::Int(q.shift_fxy(z, f, x, y)),
        });
        self.stack.push(entry);
        Ok(())
    }

    #[wasm_bindgen(js_name = zoomOutFxy)]
    pub fn zoom_out_fxy(&mut self, z: f64, policy: u8) -> Result<(), JsError> {
        let z: u8 = integer(z, "z")?;
        let policy = Policy::decode(policy)?;
        let entry = each_mode!(self.pop_for(policy)?, n => match n {
            Node::Js(q) => Node::Js(any_policy!(policy, p => q.zoom_out_fxy(z, p))),
            Node::Int(q) => Node::Int(int_policy!(policy, p => q.zoom_out_fxy(z, p))),
        });
        self.stack.push(entry);
        Ok(())
    }

    /// `axis` は 0 が F、1 が X、2 が Y。
    pub fn extrude(
        &mut self,
        axis: u8,
        z: f64,
        start: f64,
        end: f64,
        policy: u8,
    ) -> Result<(), JsError> {
        let z: u8 = integer(z, "z")?;
        let policy = Policy::decode(policy)?;
        macro_rules! extrude {
            ($q:expr, $p:ident) => {
                match axis {
                    0 => $q.extrude_f(z, integer(start, "start")?, integer(end, "end")?, $p),
                    1 => $q.extrude_x(z, integer(start, "start")?, integer(end, "end")?, $p),
                    2 => $q.extrude_y(z, integer(start, "start")?, integer(end, "end")?, $p),
                    _ => return Err(JsError::new("unknown axis")),
                }
            };
        }
        let entry = each_mode!(self.pop_for(policy)?, n => match n {
            Node::Js(q) => Node::Js(any_policy!(policy, p => extrude!(q, p))),
            Node::Int(q) => Node::Int(int_policy!(policy, p => extrude!(q, p))),
        });
        self.stack.push(entry);
        Ok(())
    }

    /// `axis` は 0 が F、1 が X、2 が Y。`direction` は 0 が座標の小さい側、1 が大きい側で、省くと両側。
    pub fn falloff(
        &mut self,
        axis: u8,
        z: f64,
        radius: f64,
        direction: Option<u8>,
        pattern: u8,
        policy: u8,
    ) -> Result<(), JsError> {
        let z: u8 = integer(z, "z")?;
        let radius: u32 = integer(radius, "radius")?;
        let direction = side(direction)?;
        let pattern = falloff_pattern(pattern)?;
        let policy = Policy::decode(policy)?;
        let entry = each_mode!(self.pop()?, n => {
            let q = self.to_int(n);
            Node::Int(int_policy!(policy, p => match axis {
                0 => q.falloff_f(z, radius, direction, pattern, p),
                1 => q.falloff_x(z, radius, direction, pattern, p),
                2 => q.falloff_y(z, radius, direction, pattern, p),
                _ => return Err(JsError::new("unknown axis")),
            }))
        });
        self.stack.push(entry);
        Ok(())
    }

    /// `kind` は 0 が filter、1 が map、2 が filterMap。filterMap は `undefined` を返した要素を取り除く。
    ///
    /// `withId` のとき `f` は `(flexId, value)`、そうでなければ `(value)` を受け取る。
    /// `flexId` は `[fz, f, xz, x, yz, y, tz, t]` の数値列。
    pub fn transform(&mut self, kind: u8, with_id: bool, f: Function) -> Result<(), JsError> {
        let entry = each_mode!(self.pop()?, n => self.transform_node(n, kind, with_id, f)?);
        self.stack.push(entry);
        Ok(())
    }

    /// `kind` は 0 が filter、1 が map、2 が filterMap。filterMap は `null` を返した要素を取り除く。
    #[wasm_bindgen(js_name = transformExpr)]
    pub fn transform_expr(&mut self, kind: u8, expr: &str) -> Result<(), JsError> {
        let entry = each_mode!(self.pop()?, n => match (kind, n) {
            (0, Node::Js(q)) => Node::Js(q.filter_values_expr(expr)),
            (0, Node::Int(q)) => Node::Int(q.filter_values_expr(expr)),
            (1, Node::Js(q)) => Node::Js(q.map_values_expr::<Value>(expr)),
            (1, Node::Int(q)) => Node::Js(q.map_values_expr::<Value>(expr)),
            (2, Node::Js(q)) => Node::Js(q.filter_map_values_expr::<Value>(expr)),
            (2, Node::Int(q)) => Node::Js(q.filter_map_values_expr::<Value>(expr)),
            _ => return Err(JsError::new("unknown transform")),
        });
        self.stack.push(entry);
        Ok(())
    }

    /// 積んだ2つを `policy` で重ね合わせる。
    pub fn merge(&mut self, policy: u8) -> Result<(), JsError> {
        let policy = Policy::decode(policy)?;
        let rhs = self.pop()?;
        let lhs = self.pop()?;
        let entry = join_modes!(lhs, rhs, (l, r) => self.merge_nodes(policy, l, r));
        self.stack.push(entry);
        Ok(())
    }

    /// `kind` は 0 が intersection、1 が difference。左側の値を残すので、右側の値は左側の型の値に置き換えてから重ねる。
    pub fn binary(&mut self, kind: u8) -> Result<(), JsError> {
        let rhs = self.pop()?;
        let lhs = self.pop()?;
        let entry = join_modes!(lhs, rhs, (l, r) => Self::binary_nodes(kind, l, r)?);
        self.stack.push(entry);
        Ok(())
    }

    pub fn validate(mut self) -> Result<(), JsValue> {
        let result = with_mode!(self.single()?, n => n.validate());
        self.finish(result)
    }

    /// `targets` の中にある部分を `[FlexId の数値列, 値の配列]` で返す。`targets` を省くと全体を返す。
    ///
    /// `overlapping` のとき `targets` で切り取らない。
    #[wasm_bindgen(unchecked_return_type = "[Float64Array, unknown[]]")]
    pub fn get(mut self, targets: Option<Vec<f64>>, overlapping: bool) -> Result<Array, JsValue> {
        let node = self.single_sync()?;
        let q = self.to_js(node);
        let output = Self::output(
            &q,
            Self::targets(targets)?,
            overlapping,
            &CancellationToken::never(),
        );
        let result = output.flex_ids().collect::<Result<Vec<_>, _>>();
        Ok(encode_entries(self.finish(result)?.into_iter()))
    }

    #[wasm_bindgen(js_name = toMap)]
    pub fn to_map(mut self) -> Result<SpatialIdMap, JsValue> {
        let node = self.single_sync()?;
        let result = self.to_js(node).get(..).collect();
        self.finish(result).map(SpatialIdMap)
    }

    #[wasm_bindgen(js_name = toSet)]
    pub fn to_set(mut self) -> Result<SpatialIdSet, JsValue> {
        let result = match self.single_sync()? {
            Node::Js(q) => q.get(..).map(|r| r.map(|(id, _)| id)).collect(),
            Node::Int(q) => q.get(..).map(|r| r.map(|(id, _)| id)).collect(),
        };
        self.finish(result).map(SpatialIdSet)
    }

    /// [`get`](Self::get) と同じだが、どちらの読み方の Query も評価できる。
    ///
    /// 非同期の評価は RangeId で返すので、同じ領域を表す FlexId に直して返す。
    ///
    /// `signal` が中断されると、`signal.reason` で reject する。
    #[wasm_bindgen(js_name = getAsync, unchecked_return_type = "[Float64Array, unknown[]]")]
    pub async fn get_async(
        mut self,
        targets: Option<Vec<f64>>,
        overlapping: bool,
        signal: Option<AbortSignal>,
    ) -> Result<Array, JsValue> {
        let targets = Self::targets(targets)?;
        let abort = Abort::new(signal)?;
        let result = with_mode!(self.single()?, n => {
            let q = self.to_js(n);
            Self::output(&q, targets, overlapping, &abort.token)
                .try_collect::<Vec<_>>()
                .await
        });
        let entries = self.finish_abortable(result, &abort)?;
        Ok(encode_entries(entries.into_iter().flat_map(
            |(range, value): (RangeId, Value)| {
                range
                    .flex_ids()
                    .map(move |flex| (flex, value.clone()))
                    .collect::<Vec<_>>()
            },
        )))
    }

    #[wasm_bindgen(js_name = toMapAsync)]
    pub async fn to_map_async(
        mut self,
        signal: Option<AbortSignal>,
    ) -> Result<SpatialIdMap, JsValue> {
        let abort = Abort::new(signal)?;
        let result = with_mode!(self.single()?, n => {
            let q = self.to_js(n);
            Self::output(&q, vec![RangeId::WHOLE], false, &abort.token)
                .try_collect()
                .await
        });
        self.finish_abortable(result, &abort).map(SpatialIdMap)
    }

    #[wasm_bindgen(js_name = toSetAsync)]
    pub async fn to_set_async(
        mut self,
        signal: Option<AbortSignal>,
    ) -> Result<SpatialIdSet, JsValue> {
        let abort = Abort::new(signal)?;
        let result = with_mode!(self.single()?, n => match n {
            Node::Js(q) => {
                Self::output(&q, vec![RangeId::WHOLE], false, &abort.token)
                    .map_ok(|(id, _)| id)
                    .try_collect()
                    .await
            }
            Node::Int(q) => {
                Self::output(&q, vec![RangeId::WHOLE], false, &abort.token)
                    .map_ok(|(id, _)| id)
                    .try_collect()
                    .await
            }
        });
        self.finish_abortable(result, &abort).map(SpatialIdSet)
    }
}
