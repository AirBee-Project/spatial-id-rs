#[cfg(test)]
mod test;

use crate::query::{Node, Query, ReadMode, SafeValue};
use crate::{Error, QueryError};
use alloc::format;
use alloc::string::ToString;
use alloc::vec::Vec;
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::sync::{Arc, LazyLock};

static STDLIB_ENV: LazyLock<Arc<cel::Env>> = LazyLock::new(|| Arc::new(cel::Env::stdlib()));

struct CelExpr(cel::Program);

impl CelExpr {
    fn compile(expr: &str) -> Result<Self, Error> {
        STDLIB_ENV
            .compile(expr)
            .map(Self)
            .map_err(|e| Error::Query(QueryError::Transform(e.to_string())))
    }

    fn eval<V: Serialize>(&self, value: &V) -> Result<cel::Value, QueryError> {
        let cel_value = cel::to_value(value).map_err(|e| QueryError::Transform(e.to_string()))?;
        let mut ctx = cel::Context::with_env(Arc::clone(&STDLIB_ENV));
        ctx.add_variable_from_value("value", cel_value);
        self.0
            .execute(&ctx)
            .map_err(|e| QueryError::Transform(e.to_string()))
    }

    fn to_json(value: &cel::Value) -> Result<serde_json::Value, QueryError> {
        Ok(match value {
            cel::Value::Null => serde_json::Value::Null,
            cel::Value::Bool(b) => serde_json::Value::Bool(*b),
            cel::Value::Int(i) => serde_json::Value::from(*i),
            cel::Value::UInt(u) => serde_json::Value::from(*u),
            cel::Value::Float(f) => serde_json::Number::from_f64(*f)
                .map(serde_json::Value::Number)
                .ok_or_else(|| QueryError::Transform(format!("non-finite float: {f}")))?,
            cel::Value::String(s) => serde_json::Value::String(s.as_str().into()),
            cel::Value::Bytes(b) => {
                serde_json::Value::Array(b.iter().copied().map(Into::into).collect())
            }
            cel::Value::List(list) => serde_json::Value::Array(
                list.iter()
                    .map(Self::to_json)
                    .collect::<Result<Vec<_>, _>>()?,
            ),
            cel::Value::Map(map) => {
                let mut obj = serde_json::Map::with_capacity(map.map.len());
                for (k, v) in map.map.iter() {
                    obj.insert(k.to_string(), Self::to_json(v)?);
                }
                serde_json::Value::Object(obj)
            }
            other => {
                return Err(QueryError::Transform(format!(
                    "unsupported CEL value: {other:?}"
                )));
            }
        })
    }

    fn decode<U: DeserializeOwned>(value: &cel::Value) -> Result<U, QueryError> {
        serde_json::from_value(Self::to_json(value)?)
            .map_err(|e| QueryError::Transform(e.to_string()))
    }
}

impl<V: SafeValue + Serialize + 'static, M: ReadMode> Query<V, M> {
    /// 各値を変数 `value` に束縛して CEL 式 `expr` を評価し、`true` を返した要素だけを残す。
    ///
    /// `expr` は構築時にコンパイルされ、構文エラーは [`validate`](Self::validate) や評価時に返る。
    /// 評価結果が真偽値でない場合は [`QueryError::Transform`] を返す。
    pub fn filter_values_expr(self, expr: &str) -> Self {
        let compiled = match CelExpr::compile(expr) {
            Ok(compiled) => compiled,
            Err(err) => return Query::new(Node::Error(err)),
        };
        if let Node::Error(err) = self.0 {
            return Query::new(Node::Error(err));
        }
        self.try_filter_map_values(move |value| match compiled.eval(&value)? {
            cel::Value::Bool(true) => Ok(Some(value)),
            cel::Value::Bool(false) => Ok(None),
            other => Err(QueryError::Transform(format!(
                "expected bool from CEL expression, got {other:?}"
            ))),
        })
    }

    /// 各値を変数 `value` に束縛して CEL 式 `expr` を評価し、結果を型 `U` へ変換して写す。
    ///
    /// `expr` は構築時にコンパイルされ、構文エラーは [`validate`](Self::validate) や評価時に返る。
    /// 実行エラーや型変換エラーは [`QueryError::Transform`] を返す。
    pub fn map_values_expr<U>(self, expr: &str) -> Query<U, M>
    where
        U: SafeValue + DeserializeOwned + 'static,
    {
        let compiled = match CelExpr::compile(expr) {
            Ok(compiled) => compiled,
            Err(err) => return Query::new(Node::Error(err)),
        };
        if let Node::Error(err) = self.0 {
            return Query::new(Node::Error(err));
        }
        self.try_filter_map_values(move |value| {
            let evaluated = compiled.eval(&value)?;
            CelExpr::decode(&evaluated).map(Some)
        })
    }

    /// 各値を変数 `value` に束縛して CEL 式 `expr` を評価し、`null` なら取り除き、それ以外は型 `U` へ変換して写す。
    ///
    /// `expr` は構築時にコンパイルされ、構文エラーは [`validate`](Self::validate) や評価時に返る。
    /// 実行エラーや型変換エラーは [`QueryError::Transform`] を返す。
    pub fn filter_map_values_expr<U>(self, expr: &str) -> Query<U, M>
    where
        U: SafeValue + DeserializeOwned + 'static,
    {
        let compiled = match CelExpr::compile(expr) {
            Ok(compiled) => compiled,
            Err(err) => return Query::new(Node::Error(err)),
        };
        if let Node::Error(err) = self.0 {
            return Query::new(Node::Error(err));
        }
        self.try_filter_map_values(move |value| match compiled.eval(&value)? {
            cel::Value::Null => Ok(None),
            evaluated => CelExpr::decode(&evaluated).map(Some),
        })
    }
}
