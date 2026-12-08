use js_sys::TypeError;
use spatial_id::query::QueryError;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use wasm_bindgen::prelude::*;

/// SpatialIdMap と Query の値として持つ、DiskValue で表せる JS の値。
///
/// 128 ビットの整数を除く DiskValue のうち、JS のプリミティブで表せるものに限る。
/// 整数は `Number.isSafeInteger` を満たすものだけを持つ。
#[derive(Clone, PartialEq, Eq)]
pub(crate) enum Value {
    /// `()`。JS では `undefined`。
    Empty,
    Bool(bool),
    Int(i64),
    String(Arc<str>),
}

impl Value {
    const MAX_SAFE_INTEGER: i64 = 9_007_199_254_740_991;

    /// `Number.isSafeInteger` を満たす数値を整数に直す。
    pub(crate) fn safe_integer(n: f64) -> Option<i64> {
        (n.fract() == 0.0 && n.abs() <= Self::MAX_SAFE_INTEGER as f64).then_some(n as i64)
    }

    /// 安全な整数の範囲を超えると `None`。
    pub(crate) fn int(n: i64) -> Option<Self> {
        (n.abs() <= Self::MAX_SAFE_INTEGER).then_some(Self::Int(n))
    }

    pub(crate) fn to_js(&self) -> JsValue {
        match self {
            Self::Empty => JsValue::UNDEFINED,
            Self::Bool(b) => JsValue::from_bool(*b),
            Self::Int(n) => JsValue::from_f64(*n as f64),
            Self::String(s) => JsValue::from_str(s),
        }
    }
}

impl TryFrom<&JsValue> for Value {
    type Error = JsValue;

    fn try_from(value: &JsValue) -> Result<Self, Self::Error> {
        if let Some(n) = value.as_f64() {
            return Self::safe_integer(n)
                .map(Self::Int)
                .ok_or_else(|| TypeError::new("a number value must be a safe integer").into());
        }
        if let Some(s) = value.as_string() {
            return Ok(Self::String(Arc::from(s)));
        }
        if let Some(b) = value.as_bool() {
            return Ok(Self::Bool(b));
        }
        if value.is_undefined() {
            return Ok(Self::Empty);
        }
        Err(TypeError::new("value must be a safe integer, string, boolean, or undefined").into())
    }
}

/// 呼び出し元スレッド外へ出ない JS の値を [`Send`] + [`Sync`] 境界へ渡すためのラッパー。
#[derive(Clone, Default)]
pub(crate) struct Local<T>(T);

impl<T> Local<T> {
    pub(crate) fn new(value: T) -> Self {
        Self(value)
    }

    /// フィールド直接アクセスによるクロージャの部分キャプチャを防ぎ、ラッパーごと保持させるために使う。
    pub(crate) fn get(&self) -> &T {
        &self.0
    }
}

// SAFETY: wasm32 では二項演算を別スレッドへ分岐させないため、JS の値に触る処理は呼び出し元スレッドに留まる
unsafe impl<T> Send for Local<T> {}
unsafe impl<T> Sync for Local<T> {}

/// Query の評価中に起きた JS 側の失敗を、評価を終えてから投げるために持つ。
///
/// 失敗を検知した時点で [`QueryError::Transform`] を返して評価を打ち切り、元の [`JsValue`] はここに覚えておく。
#[derive(Clone, Default)]
pub(crate) struct Failure(Local<Rc<RefCell<Option<JsValue>>>>);

impl Failure {
    /// 最初の JS エラーだけを記録し、[`QueryError::Transform`] を返して評価を打ち切る。
    pub(crate) fn fail(&self, error: JsValue) -> QueryError {
        let mut slot = self.0.get().borrow_mut();
        if slot.is_none() {
            *slot = Some(error);
        }
        QueryError::Transform(String::new())
    }

    pub(crate) fn take(&self) -> Option<JsValue> {
        self.0.get().borrow_mut().take()
    }
}
