use super::FlexTreeCore;
use super::node::{Branch, Node};
use crate::collection::format::{self, EncodedValue};
use alloc::boxed::Box;

impl FlexTreeCore<EncodedValue> {
    /// [`FlexId::ROOTS`](crate::FlexId::ROOTS) の順のルートを、ファイルに書く形の Node にしたもの。
    pub(crate) fn to_disk_roots(&self) -> [Option<format::Node>; 2] {
        [&self.upper_root, &self.lower_root].map(|root| root.as_ref().map(format::Node::from))
    }
}

impl From<&Node<EncodedValue>> for format::Node {
    fn from(node: &Node<EncodedValue>) -> Self {
        let skip = |path, child| format::Node::Skip {
            path,
            child: Box::new(child),
        };
        match node {
            Node::Value(value) => format::Node::Value(value.clone()),
            Node::Branch(branch) => (&**branch).into(),
            Node::LongSkip(long) => skip(long.path, (&long.child).into()),
            Node::ShortSkipValue(path, value) => {
                skip((*path).into(), format::Node::Value(value.clone()))
            }
            Node::ShortSkipBranch(path, branch) => skip((*path).into(), (&**branch).into()),
        }
    }
}

impl From<&Branch<EncodedValue>> for format::Node {
    fn from(branch: &Branch<EncodedValue>) -> Self {
        format::Node::Branch {
            dimension: branch.dimension,
            split_dimensions: branch.split_dimensions,
            lower: Box::new((&branch.lower).into()),
            upper: Box::new((&branch.upper).into()),
        }
    }
}
