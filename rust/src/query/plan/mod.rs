//! [`Query`] を JSON に書き出し、読み込んで戻すための [`QueryPlan`]。

mod json;
pub(crate) mod ops;

use crate::collection::DiskValue;
use crate::query::{
    CancellationToken, DynSource, Node, Query, QueryError, QueryIter, QueryStream, ReadMode,
    SafeValue, Source,
};
use crate::{Error, RangeId};
use alloc::string::{String, ToString};
use alloc::sync::Arc;
use alloc::vec::Vec;
use serde::{Deserialize, Serialize};

pub struct QueryPlan<V: DiskValue> {
    root: Node<V>,
    unopened: Vec<Arc<str>>,
    unknown: Option<String>,
}

struct Unopened;

impl<V> DynSource<V> for Unopened {
    fn read<'a>(
        &'a self,
        _targets: &[RangeId],
        _token: &CancellationToken,
    ) -> Result<QueryIter<'a, V>, Error> {
        unreachable!("開いていない入力源を読んだ")
    }

    fn read_async<'a>(
        &'a self,
        _targets: &'a [RangeId],
        _token: &'a CancellationToken,
    ) -> QueryStream<'a, V> {
        unreachable!("開いていない入力源を読んだ")
    }
}

fn invalid(message: impl Into<String>) -> Error {
    QueryError::InvalidPlan(message.into()).into()
}

impl<V: DiskValue, M: ReadMode> TryFrom<&Query<V, M>> for QueryPlan<V> {
    type Error = Error;

    fn try_from(query: &Query<V, M>) -> Result<Self, Error> {
        query.0.validate()?;
        serde_json::to_value(json::PlanRef(&query.0)).map_err(|e| invalid(e.to_string()))?;
        Ok(Self {
            root: query.0.clone(),
            unopened: Vec::new(),
            unknown: None,
        })
    }
}

impl<V: DiskValue> Serialize for QueryPlan<V> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        json::Document {
            version: json::VERSION,
            query: json::PlanRef(&self.root),
        }
        .serialize(serializer)
    }
}

impl<'de, V: DiskValue> Deserialize<'de> for QueryPlan<V> {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let document = json::Document::<json::JsonPlan>::deserialize(deserializer)?;
        Self::from_document(document).map_err(serde::de::Error::custom)
    }
}

impl<V: DiskValue> QueryPlan<V> {
    fn from_document(document: json::Document<json::JsonPlan>) -> Result<Self, Error> {
        if document.version != json::VERSION {
            return Err(invalid(alloc::format!(
                "対応していない version: {}",
                document.version
            )));
        }
        let root = document.query.into_node::<V>(&V::type_name())?;
        root.validate()?;
        let unopened = root.sources().into_iter().map(Arc::from).collect();
        Ok(Self {
            root,
            unopened,
            unknown: None,
        })
    }

    pub fn sources(&self) -> Vec<&str> {
        self.root.sources()
    }

    pub fn source<S>(mut self, name: &str, source: S) -> Self
    where
        S: Source<Value = V> + Into<Query<V, S::Mode>> + 'static,
    {
        // 入力源から作った Query は必ず Node::Source になる
        let Node::Source(source, _) = source.query().0 else {
            unreachable!("入力源から作った Query が入力源の節になっていない")
        };
        if self.root.bind(name, &source) {
            self.unopened.retain(|n| &**n != name);
        } else {
            self.unknown.get_or_insert_with(|| name.into());
        }
        self
    }

    pub fn build<M: ReadMode>(self) -> Result<Query<V, M>, Error> {
        if let Some(name) = &self.unknown {
            return Err(invalid(alloc::format!("入力源 `{name}` がない")));
        }
        if let Some(name) = self.unopened.first() {
            return Err(invalid(alloc::format!("入力源 `{name}` を source で渡す")));
        }
        let mut is_async = false;
        self.root
            .for_each_source(&mut |_, source| is_async |= source.is_async());
        if is_async && !M::ASYNC {
            return Err(invalid(
                "非同期でしか読めない入力源を含むので、ReadAsync の Query にする",
            ));
        }
        Ok(Query::new(self.root))
    }
}

impl<V: DiskValue> Node<V> {
    fn for_each_source<'a>(&'a self, f: &mut impl FnMut(&'a Arc<str>, &'a Arc<dyn DynSource<V>>)) {
        match self {
            Node::Source(source, Some(name)) => f(name, source),
            Node::Source(_, None) | Node::Error(_) => {}
            Node::Unary(_, input) => input.for_each_source(f),
            Node::Binary(_, lhs, rhs) => {
                lhs.for_each_source(f);
                rhs.for_each_source(f);
            }
        }
    }

    fn sources(&self) -> Vec<&str> {
        let mut sources: Vec<&str> = Vec::new();
        self.for_each_source(&mut |name, _| {
            if !sources.contains(&&**name) {
                sources.push(name);
            }
        });
        sources
    }

    fn bind(&mut self, name: &str, source: &Arc<dyn DynSource<V>>) -> bool {
        match self {
            Node::Source(old, Some(n)) if &**n == name => {
                *old = source.clone();
                true
            }
            Node::Source(..) | Node::Error(_) => false,
            Node::Unary(_, input) => input.bind(name, source),
            Node::Binary(_, lhs, rhs) => {
                let left = lhs.bind(name, source);
                rhs.bind(name, source) || left
            }
        }
    }
}

impl<V: SafeValue + 'static, M: ReadMode> Query<V, M> {
    pub fn named(self, name: impl Into<Arc<str>>) -> Self {
        let node = match self.0 {
            Node::Source(source, _) if !source.is_transform() => {
                Node::Source(source, Some(name.into()))
            }
            Node::Error(e) => Node::Error(e),
            _ => Node::Error(invalid("named は入力源から作った直後の Query にだけ使える")),
        };
        Query::new(node)
    }
}
