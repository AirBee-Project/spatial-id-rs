//! 値の型ごとに、JSON の演算子を演算子の型として読む。

use super::invalid;
use crate::Error;
use crate::query::merge_policy::sealed::Named;
use crate::query::merge_policy::{Average, KeepExisting, Max, Min, Overwrite, SaturatingSub, Sum};
use crate::query::ops::binary::merge::Merge;
use crate::query::ops::unary::extrude::Extrude;
use crate::query::ops::unary::falloff::Falloff;
use crate::query::ops::unary::shift::Shift;
use crate::query::ops::unary::zoom_out::ZoomOut;
use crate::query::{BinaryOperator, QueryError, UnaryOperator};
use alloc::string::{String, ToString};
use alloc::sync::Arc;
use serde::de::DeserializeOwned;
use serde_json::Value;

pub(crate) mod sealed {
    use crate::Error;
    use crate::query::{BinaryOperator, SafeValue, UnaryOperator};
    use alloc::sync::Arc;
    use serde_json::Value;

    /// 規則の型は JSON の中では名前でしかないので、値の型ごとに、使える規則を名前から選んで演算子を読む。
    ///
    /// `merge` などの規則のうち、`sum` と `saturatingSub` と `falloff` は整数の型でしか使えない。
    /// `average` は `u16`、`u32`、`u64`、`i32`、`i64` でしか使えない。
    pub trait Sealed: SafeValue + 'static {
        fn unary(op: Value) -> Result<Arc<dyn UnaryOperator<Self>>, Error>;
        fn binary(op: Value) -> Result<Arc<dyn BinaryOperator<Self>>, Error>;
    }
}

/// `op` を `T` として読む。
fn read<T: DeserializeOwned>(op: Value) -> Result<T, Error> {
    serde_json::from_value(untag(op)).map_err(|e| invalid(e.to_string()))
}

/// 構造体に付けた serde の `tag` は書き出しにしか効かず、読むときは知らない欄として断られるので、名前で型を選んだあとに外す。
pub(super) fn untag(mut value: Value) -> Value {
    if let Value::Object(map) = &mut value {
        map.remove("op");
        map.remove("kind");
    }
    value
}

/// `op` の `tag` の欄の名前と、`policy` の欄の規則の名前を取り出す。
fn names(op: &Value, tag: &str) -> Result<(String, Option<String>), Error> {
    let name = op
        .get(tag)
        .and_then(Value::as_str)
        .ok_or_else(|| invalid(alloc::format!("`{tag}` がない")))?;
    let policy = op.get("policy").and_then(Value::as_str).map(String::from);
    Ok((name.into(), policy))
}

/// 規則の型を名前から選び、`$P` に入れて `$body` を評価する。`$allowed` にない規則はエラーにする。
macro_rules! dispatch {
    ($policy:expr, [$($allowed:ident),*], $P:ident => $body:expr) => {
        match $policy.as_deref() {
            $(Some(name) if name == <$allowed as Named>::NAME => {
                type $P = $allowed;
                $body
            })*
            None => return Err(invalid("`policy` がない")),
            Some(_) => {
                return Err(QueryError::InvalidParameter("知らない規則か、この値の型では使えない規則を含む").into())
            }
        }
    };
}

macro_rules! impl_plan_value {
    ($numeric:tt, $allowed:tt, $($t:ty),*) => {$(
        impl sealed::Sealed for $t {
            fn unary(op: Value) -> Result<Arc<dyn UnaryOperator<Self>>, Error> {
                let (name, policy) = names(&op, "op")?;
                Ok(match name.as_str() {
                    "shift" => Arc::new(read::<Shift>(op)?),
                    "zoomOut" => dispatch!(policy, $allowed, P => Arc::new(read::<ZoomOut<Self, P>>(op)?)),
                    "extrude" => dispatch!(policy, $allowed, P => Arc::new(read::<Extrude<P>>(op)?)),
                    "falloff" => impl_plan_value!(@falloff $numeric, $allowed, policy, op),
                    other => return Err(invalid(alloc::format!("知らない演算 `{other}`"))),
                })
            }

            fn binary(op: Value) -> Result<Arc<dyn BinaryOperator<Self>>, Error> {
                let (name, policy) = names(&op, "kind")?;
                Ok(match name.as_str() {
                    "merge" => dispatch!(policy, $allowed, P => Arc::new(read::<Merge<Self, P>>(op)?)),
                    other => return Err(invalid(alloc::format!("知らない演算 `{other}`"))),
                })
            }
        }
    )*};
    (@falloff numeric, $allowed:tt, $policy:expr, $op:expr) => {
        dispatch!($policy, $allowed, P => Arc::new(read::<Falloff<P>>($op)?))
    };
    (@falloff other, $allowed:tt, $policy:expr, $op:expr) => {{
        let _ = ($policy, $op);
        return Err(QueryError::InvalidParameter("falloff は整数の値でしか使えない").into());
    }};
}

impl_plan_value!(
    numeric,
    [
        Overwrite,
        KeepExisting,
        Sum,
        Max,
        Min,
        Average,
        SaturatingSub
    ],
    u16,
    u32,
    u64,
    i32,
    i64
);
// Average は値を u16 の個数で割るので、u16 から変換できない型では使えない
impl_plan_value!(
    numeric,
    [Overwrite, KeepExisting, Sum, Max, Min, SaturatingSub],
    u8,
    i8,
    i16
);
impl_plan_value!(other, [Overwrite, KeepExisting, Max, Min], (), bool, String);
