//! disk 形式のファイルの中身。disk は読み書きし、http は読むだけ。値の型 [`DiskValue`] だけは `QueryPlan` も使うので、feature がなくても使える。
// 書き込み側は disk だけが使うので、http だけのときは使われない
#![cfg_attr(not(feature = "disk"), allow(dead_code))]

#[cfg(any(feature = "disk", feature = "http"))]
mod leaves;
#[cfg(any(feature = "disk", feature = "http"))]
mod meta_page;
#[cfg(any(feature = "disk", feature = "http"))]
mod node;
#[cfg(any(feature = "disk", feature = "http"))]
mod node_page;
#[cfg(any(feature = "disk", feature = "http"))]
mod page;
#[cfg(any(feature = "disk", feature = "http"))]
mod page_cache;
mod value;

#[cfg(any(feature = "disk", feature = "http"))]
pub(crate) use self::page_cache::PageCache;
pub use self::value::DiskValue;
#[cfg(any(feature = "disk", feature = "http"))]
pub(crate) use self::{leaves::Leaves, meta_page::MetaPage, node::EncodedValue, node::Node};
#[cfg(any(feature = "disk", feature = "http"))]
pub(crate) use self::{node::NodeKind, node_page::NodePage, page::Page, page::PageId};
