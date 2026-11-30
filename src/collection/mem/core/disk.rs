use super::FlexTreeCore;
use super::node::{Branch, Node};
use crate::StorageError;
use crate::collection::format::{self, DiskValue, EncodedValue};
use alloc::boxed::Box;

impl<V: DiskValue> FlexTreeCore<V> {
    /// [`FlexId::ROOTS`](crate::FlexId::ROOTS) の順のルートを、ファイルに書く形の Node にしたもの。
    pub(crate) fn to_disk_roots(&self) -> Result<[Option<format::Node>; 2], StorageError> {
        let convert =
            |root: &Option<Node<V>>| root.as_ref().map(format::Node::try_from).transpose();
        Ok([convert(&self.upper_root)?, convert(&self.lower_root)?])
    }
}

impl<V: DiskValue> TryFrom<&Node<V>> for format::Node {
    type Error = StorageError;

    fn try_from(node: &Node<V>) -> Result<Self, StorageError> {
        let skip = |path, child| format::Node::Skip {
            path,
            child: Box::new(child),
        };
        Ok(match node {
            Node::Value(value) => format::Node::Value(EncodedValue::encode(value)?),
            Node::Branch(branch) => (&**branch).try_into()?,
            Node::LongSkip(long) => skip(long.path, (&long.child).try_into()?),
            Node::ShortSkipValue(path, value) => skip(
                (*path).into(),
                format::Node::Value(EncodedValue::encode(value)?),
            ),
            Node::ShortSkipBranch(path, branch) => skip((*path).into(), (&**branch).try_into()?),
        })
    }
}

impl<V: DiskValue> TryFrom<&Branch<V>> for format::Node {
    type Error = StorageError;

    fn try_from(branch: &Branch<V>) -> Result<Self, StorageError> {
        Ok(format::Node::Branch {
            dimension: branch.dimension,
            split_dimensions: branch.split_dimensions,
            lower: Box::new((&branch.lower).try_into()?),
            upper: Box::new((&branch.upper).try_into()?),
        })
    }
}
