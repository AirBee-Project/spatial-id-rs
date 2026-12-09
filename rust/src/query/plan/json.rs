use super::ops::untag;
use super::{Location, Unopened, invalid};
use crate::Error;
use crate::collection::DiskValue;
use crate::query::{BinaryOperator, Node, UnaryOperator};
use alloc::boxed::Box;
use alloc::string::{String, ToString};
use alloc::sync::Arc;
use alloc::vec::Vec;
use serde::ser::Error as _;
use serde::{Deserialize, Serialize, Serializer};
use serde_json::{Map, Value};

pub(super) const VERSION: u32 = 1;

/// JSON の最上位。書くときは `P` に [`PlanRef`]、読むときは [`JsonPlan`] を入れる。
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Document<P> {
    pub(super) version: u32,
    pub(super) query: P,
}

/// 書き出す Query の木。入力と、それに順に掛ける単項演算子の並びとして書く。
pub(super) struct PlanRef<'a, V: DiskValue>(pub(super) &'a Node<V>);

#[derive(Serialize)]
#[serde(bound = "")]
struct PlanOut<'a, V: DiskValue> {
    input: InputOut<'a, V>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    ops: Vec<&'a dyn UnaryOperator<V>>,
}

#[derive(Serialize)]
#[serde(untagged, bound = "")]
enum InputOut<'a, V: DiskValue> {
    Source(JsonSource),
    Binary {
        #[serde(flatten)]
        op: &'a dyn BinaryOperator<V>,
        left: PlanRef<'a, V>,
        right: PlanRef<'a, V>,
    },
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename = "source", deny_unknown_fields)]
struct JsonSource {
    name: String,
    #[serde(rename = "type")]
    value_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    default: Option<Location>,
}

impl<V: DiskValue> Serialize for PlanRef<'_, V> {
    /// 関数を受け取る演算や、名前のない入力源を含めばエラーを返す。
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // 単項演算は1つの Unary に続けて積まれるので、入力は Unary にならない
        let (input, ops) = match self.0 {
            Node::Unary(ops, input) => (&**input, ops.iter().map(|op| &**op).collect()),
            node => (node, Vec::new()),
        };
        let input = match input {
            Node::Source(source, Some(name)) => InputOut::Source(JsonSource {
                name: name.to_string(),
                value_type: V::type_name(),
                default: source.location(),
            }),
            Node::Source(source, None) if source.is_transform() => {
                return Err(S::Error::custom("関数を受け取る演算を含む"));
            }
            Node::Source(_, None) => {
                return Err(S::Error::custom("named で名前を付けていない入力源を含む"));
            }
            Node::Binary(op, lhs, rhs) => InputOut::Binary {
                op: &**op,
                left: PlanRef(lhs),
                right: PlanRef(rhs),
            },
            Node::Unary(..) => return Err(S::Error::custom("単項演算が入れ子になっている")),
            Node::Error(e) => return Err(S::Error::custom(e)),
        };
        PlanOut { input, ops }.serialize(serializer)
    }
}

/// 読み込んだ Query の木。演算子は名前を見て型を選ぶまで JSON の値のまま持つ。
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct JsonPlan {
    /// 入力源（`"kind": "source"`）か、二項演算子に `left` と `right` を足したもの。
    input: Map<String, Value>,
    #[serde(default)]
    ops: Vec<Value>,
}

impl JsonPlan {
    /// `node` の形に戻す。入力源は [`Unopened`] にしておく。
    pub(super) fn into_node<V: DiskValue>(mut self, type_name: &str) -> Result<Node<V>, Error> {
        let input = if self.input.get("kind").and_then(Value::as_str) == Some("source") {
            let source: JsonSource = serde_json::from_value(untag(Value::Object(self.input)))
                .map_err(|e| invalid(e.to_string()))?;
            let JsonSource {
                name, value_type, ..
            } = &source;
            if value_type != type_name {
                return Err(invalid(alloc::format!(
                    "入力源 `{name}` の値の型が JSON では `{value_type}` だが、読み込む型は `{type_name}`"
                )));
            }
            Node::Source(Arc::new(Unopened(source.default)), Some(source.name.into()))
        } else {
            let mut side = |key: &str| -> Result<Node<V>, Error> {
                let plan = self
                    .input
                    .remove(key)
                    .ok_or_else(|| invalid(alloc::format!("二項演算に `{key}` がない")))?;
                let plan: Self =
                    serde_json::from_value(plan).map_err(|e| invalid(e.to_string()))?;
                plan.into_node(type_name)
            };
            let (left, right) = (side("left")?, side("right")?);
            let op = V::binary(Value::Object(self.input))?;
            Node::Binary(op, Box::new(left), Box::new(right))
        };
        if self.ops.is_empty() {
            return Ok(input);
        }
        let ops = self
            .ops
            .into_iter()
            .map(V::unary)
            .collect::<Result<_, _>>()?;
        Ok(Node::Unary(ops, Box::new(input)))
    }
}
