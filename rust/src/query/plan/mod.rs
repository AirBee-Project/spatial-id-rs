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
    unopened: Vec<(Arc<str>, Option<Location>)>,
    unknown: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Location {
    /// ファイルのパス。相対パスは、開くときの作業フォルダから辿る。`disk` feature で開ける。
    File(String),
    /// HTTP の URL。`http` feature で開ける。
    Url(String),
}

impl Location {
    #[cfg_attr(
        not(any(feature = "disk", feature = "http")),
        allow(clippy::unused_async)
    )]
    async fn open<V: DiskValue>(&self) -> Result<Arc<dyn DynSource<V>>, Error> {
        match self {
            #[cfg(feature = "disk")]
            Self::File(path) => {
                // disk の open は無いファイルを作るので、JSON の書き間違いで空のファイルができないよう先に確かめる
                if !std::path::Path::new(path).exists() {
                    return Err(invalid(alloc::format!("ファイル `{path}` がない")));
                }
                let map = crate::collection::disk::SpatialIdMap::<V>::open(path).await?;
                Ok(Arc::new(crate::query::SyncBox(map)))
            }
            #[cfg(feature = "http")]
            Self::Url(url) => {
                let map = crate::collection::http::SpatialIdMap::<V>::open(url.as_str()).await?;
                Ok(Arc::new(crate::query::AsyncBox(map)))
            }
            #[allow(unreachable_patterns)]
            other => Err(invalid(alloc::format!(
                "{other:?} を開く feature が有効になっていない"
            ))),
        }
    }
}

struct Unopened(Option<Location>);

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

    fn location(&self) -> Option<Location> {
        self.0.clone()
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
        query.0.check_locations()?;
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
        root.check_locations()?;
        let unopened = root
            .sources()
            .into_iter()
            .map(|(name, location)| (name.into(), location))
            .collect();
        Ok(Self {
            root,
            unopened,
            unknown: None,
        })
    }

    pub fn sources(&self) -> Vec<(&str, Option<Location>)> {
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
            self.unopened.retain(|(n, _)| &**n != name);
        } else {
            self.unknown.get_or_insert_with(|| name.into());
        }
        self
    }

    pub async fn build<M: ReadMode>(mut self) -> Result<Query<V, M>, Error> {
        if let Some(name) = &self.unknown {
            return Err(invalid(alloc::format!("入力源 `{name}` がない")));
        }
        // ファイルを開いてから足りない入力源に気づくと開いた分が無駄になるので、先に確かめる
        if let Some((name, _)) = self
            .unopened
            .iter()
            .find(|(_, location)| location.is_none())
        {
            return Err(invalid(alloc::format!(
                "入力源 `{name}` に既定の場所がないので、source で渡す"
            )));
        }
        for (name, location) in core::mem::take(&mut self.unopened) {
            if let Some(location) = location {
                let source = location.open::<V>().await?;
                self.root.bind(&name, &source);
            }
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

    fn sources(&self) -> Vec<(&str, Option<Location>)> {
        let mut sources: Vec<(&str, Option<Location>)> = Vec::new();
        self.for_each_source(&mut |name, source| {
            if sources.iter().all(|(n, _)| *n != &**name) {
                sources.push((name, source.location()));
            }
        });
        sources
    }

    fn check_locations(&self) -> Result<(), Error> {
        let sources = self.sources();
        let mut conflict = None;
        self.for_each_source(&mut |name, source| {
            if sources
                .iter()
                .any(|(n, location)| *n == &**name && *location != source.location())
            {
                conflict = Some(name.clone());
            }
        });
        match conflict {
            Some(name) => Err(invalid(alloc::format!(
                "入力源 `{name}` に別々の既定の場所がある"
            ))),
            None => Ok(()),
        }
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
