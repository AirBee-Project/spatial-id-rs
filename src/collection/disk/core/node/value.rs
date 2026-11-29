use super::Node;
use crate::StorageError;
use crate::collection::disk::DiskValue;
use alloc::boxed::Box;

/// Node が持つ、エンコードした [`MAX_LEN`](Self::MAX_LEN) バイト以下の値のバイト列。一致の判定はバイト列で行う。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct EncodedValue(Box<[u8]>);

impl EncodedValue {
    /// [`DiskValue::encode`] が書くバイト列の最大長。
    pub(crate) const MAX_LEN: usize = 128;

    pub(in crate::collection::disk::core) fn encode<V: DiskValue>(
        value: &V,
    ) -> Result<Self, StorageError> {
        let bytes = value.encode();
        let bytes = bytes.as_ref();
        if bytes.len() > Self::MAX_LEN {
            return Err(StorageError::ValueTooLarge);
        }
        Ok(EncodedValue(bytes.into()))
    }

    pub(in crate::collection::disk::core) fn from_bytes(bytes: &[u8]) -> Self {
        debug_assert!(bytes.len() <= Self::MAX_LEN);
        EncodedValue(bytes.into())
    }

    pub(in crate::collection::disk::core) fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

impl Node {
    pub(super) fn decode_value(bytes: &[u8]) -> Result<Self, StorageError> {
        if bytes.len() > EncodedValue::MAX_LEN {
            return Err(StorageError::Corrupt);
        }
        Ok(Node::Value(EncodedValue::from_bytes(bytes)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::collection::disk::core::node::NodeKind;

    #[test]
    fn encode_rejects_value_longer_than_max_len() {
        assert!(EncodedValue::encode(&vec![0u8; EncodedValue::MAX_LEN]).is_ok());
        assert_eq!(
            EncodedValue::encode(&vec![0u8; EncodedValue::MAX_LEN + 1]),
            Err(StorageError::ValueTooLarge)
        );
    }

    #[test]
    fn decode_rejects_value_longer_than_max_len() {
        let bytes = [7u8; EncodedValue::MAX_LEN + 1];
        assert!(Node::decode(NodeKind::Value, &bytes[..EncodedValue::MAX_LEN]).is_ok());
        assert_eq!(
            Node::decode(NodeKind::Value, &bytes),
            Err(StorageError::Corrupt)
        );
    }
}
