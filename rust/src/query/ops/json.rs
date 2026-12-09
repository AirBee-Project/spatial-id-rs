//! 演算子の構造体を JSON に読み書きするための、欄ごとの変換。

/// 規則の型 `P` を、JSON では規則の名前として書く。
pub(crate) mod policy {
    use crate::query::merge_policy::sealed::Named;
    use alloc::string::String;
    use core::marker::PhantomData;
    use serde::de::Error as _;
    use serde::{Deserialize, Deserializer, Serializer};

    pub(crate) fn serialize<P: Named, S: Serializer>(
        _: &PhantomData<fn() -> P>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(P::NAME)
    }

    /// 読む側は名前から `P` を選んでから読むので、名前が `P` と合うかだけを確かめる。
    // serde の with は欄の型そのものを返す必要があるので、型を分けられない
    #[allow(clippy::type_complexity)]
    pub(crate) fn deserialize<'de, P: Named, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<PhantomData<fn() -> P>, D::Error> {
        match String::deserialize(deserializer)? == P::NAME {
            true => Ok(PhantomData),
            false => Err(D::Error::custom("規則の名前が演算子の型と合わない")),
        }
    }
}

/// [`ZoomLevel`](crate::ZoomLevel) は公開の型なので serde を実装せず、JSON では数で書く。
pub(crate) mod zoom {
    use crate::ZoomLevel;
    use serde::de::Error as _;
    use serde::{Deserialize, Deserializer, Serializer};

    pub(crate) fn serialize<S: Serializer>(
        z: &ZoomLevel,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.serialize_u8(z.get())
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<ZoomLevel, D::Error> {
        ZoomLevel::new(u8::deserialize(deserializer)?).map_err(D::Error::custom)
    }
}

/// [`Side`](crate::Side) は公開の型なので serde を実装せず、JSON の名前との対応をここに置く。
pub(crate) mod direction {
    use crate::Side;
    use alloc::string::String;
    use serde::de::Error as _;
    use serde::{Deserialize, Deserializer, Serializer};

    pub(crate) fn serialize<S: Serializer>(
        side: &Option<Side>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        match side {
            Some(Side::Lower) => serializer.serialize_str("lower"),
            Some(Side::Upper) => serializer.serialize_str("upper"),
            None => serializer.serialize_none(),
        }
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<Side>, D::Error> {
        match Option::<String>::deserialize(deserializer)?.as_deref() {
            None => Ok(None),
            Some("lower") => Ok(Some(Side::Lower)),
            Some("upper") => Ok(Some(Side::Upper)),
            Some(other) => Err(D::Error::unknown_variant(other, &["lower", "upper"])),
        }
    }
}

/// [`FalloffPattern`](crate::query::FalloffPattern) は公開の型なので serde を実装せず、JSON の名前との対応をここに置く。
pub(crate) mod pattern {
    use crate::query::FalloffPattern;
    use alloc::string::String;
    use serde::de::Error as _;
    use serde::{Deserialize, Deserializer, Serializer};

    pub(crate) fn serialize<S: Serializer>(
        pattern: &FalloffPattern,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(match pattern {
            FalloffPattern::Linear => "linear",
            FalloffPattern::QuadraticIn => "quadraticIn",
            FalloffPattern::QuadraticOut => "quadraticOut",
        })
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<FalloffPattern, D::Error> {
        match String::deserialize(deserializer)?.as_str() {
            "linear" => Ok(FalloffPattern::Linear),
            "quadraticIn" => Ok(FalloffPattern::QuadraticIn),
            "quadraticOut" => Ok(FalloffPattern::QuadraticOut),
            other => Err(D::Error::unknown_variant(
                other,
                &["linear", "quadraticIn", "quadraticOut"],
            )),
        }
    }
}
