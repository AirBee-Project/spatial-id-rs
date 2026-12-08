use js_sys::TypeError;
use serde::{Deserialize, Deserializer, Serialize, Serializer, de};
use spatial_id::query::QueryError;
use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;
use std::sync::Arc;
use wasm_bindgen::prelude::*;

/// SpatialIdMap と Query の値として持つ、JS のプリミティブ値。
///
/// 比較は JS の `===` にそろえて、`f64` の `PartialEq` をそのまま使う（`-0.0 == 0.0`、`NaN != NaN`）。
#[derive(Clone, PartialEq)]
pub(crate) enum Value {
    Undefined,
    Null,
    Bool(bool),
    Number(f64),
    String(Arc<str>),
}

impl Value {
    pub(crate) const MAX_SAFE_INTEGER: f64 = 9_007_199_254_740_991.0;

    pub(crate) fn to_js(&self) -> JsValue {
        match self {
            Self::Undefined => JsValue::UNDEFINED,
            Self::Null => JsValue::NULL,
            Self::Bool(b) => JsValue::from_bool(*b),
            Self::Number(n) => JsValue::from_f64(*n),
            Self::String(s) => JsValue::from_str(s),
        }
    }
}

impl TryFrom<&JsValue> for Value {
    type Error = JsValue;

    fn try_from(value: &JsValue) -> Result<Self, Self::Error> {
        if let Some(n) = value.as_f64() {
            return Ok(Self::Number(n));
        }
        if let Some(s) = value.as_string() {
            return Ok(Self::String(Arc::from(s)));
        }
        if let Some(b) = value.as_bool() {
            return Ok(Self::Bool(b));
        }
        if value.is_undefined() {
            return Ok(Self::Undefined);
        }
        if value.is_null() {
            return Ok(Self::Null);
        }
        Err(TypeError::new("value must be a number, string, boolean, null, or undefined").into())
    }
}

impl Serialize for Value {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Undefined | Self::Null => serializer.serialize_unit(),
            Self::Bool(b) => serializer.serialize_bool(*b),
            // CEL は int と double を別型として扱うため、安全な整数は int として渡す
            Self::Number(n) if n.fract() == 0.0 && n.abs() <= Self::MAX_SAFE_INTEGER => {
                serializer.serialize_i64(*n as i64)
            }
            Self::Number(n) => serializer.serialize_f64(*n),
            Self::String(s) => serializer.serialize_str(s),
        }
    }
}

impl<'de> Deserialize<'de> for Value {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct ValueVisitor;

        impl de::Visitor<'_> for ValueVisitor {
            type Value = Value;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a number, string, boolean, or null")
            }

            fn visit_unit<E>(self) -> Result<Self::Value, E> {
                Ok(Value::Null)
            }

            fn visit_none<E>(self) -> Result<Self::Value, E> {
                Ok(Value::Null)
            }

            fn visit_bool<E>(self, v: bool) -> Result<Self::Value, E> {
                Ok(Value::Bool(v))
            }

            fn visit_i64<E>(self, v: i64) -> Result<Self::Value, E> {
                Ok(Value::Number(v as f64))
            }

            fn visit_u64<E>(self, v: u64) -> Result<Self::Value, E> {
                Ok(Value::Number(v as f64))
            }

            fn visit_f64<E>(self, v: f64) -> Result<Self::Value, E> {
                Ok(Value::Number(v))
            }

            fn visit_str<E>(self, v: &str) -> Result<Self::Value, E> {
                Ok(Value::String(Arc::from(v)))
            }

            fn visit_string<E>(self, v: String) -> Result<Self::Value, E> {
                Ok(Value::String(Arc::from(v)))
            }
        }

        deserializer.deserialize_any(ValueVisitor)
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
