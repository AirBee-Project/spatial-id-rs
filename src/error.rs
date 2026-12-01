use alloc::string::String;

use crate::Coordinate;
use core::{error, fmt};

/// 本クレートで発生し得るエラーを表す最上位の型。
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum Error {
    /// 空間IDまわりのエラー。
    SpatialId(SpatialIdError),

    /// Geometry まわりのエラー。
    Geometry(GeometryError),

    /// クエリまわりのエラー。
    Query(QueryError),

    /// disk・http のファイルの読み書きまわりのエラー。
    #[cfg(any(feature = "disk", feature = "http"))]
    Storage(StorageError),
}

/// disk・http のファイルの読み書きで発生するエラー。
#[cfg(any(feature = "disk", feature = "http"))]
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum StorageError {
    /// I/O エラー。`kind` で原因の種類を見分けられる。
    Io {
        kind: std::io::ErrorKind,
        message: String,
    },
    /// ファイルの中身が想定した形式になっていない（チェックサム不一致や不正データ）。
    Corrupt,
    /// ディスク I/O を担うスレッドが止まっていて、要求を処理できない。
    WorkerStopped,
    /// ファイル形式のバージョンか、ファイルを作ったときの値の型が、開こうとしたものと合わない。
    Incompatible,
    /// ほかのハンドルがファイルを開いていて、排他ロックを取れない。同じプロセスの中で同じファイルを2回開いた場合も含む。
    Locked,
    /// 値のバイト列が、[`SpatialIdMap::MAX_VALUE_LEN`](crate::collection::disk::SpatialIdMap::MAX_VALUE_LEN) を超えている。
    ValueTooLarge,
    /// HTTP のリクエストが失敗した。`status` は応答のステータスコードで、応答を受け取れなかったときは [`None`]。
    #[cfg(feature = "http")]
    Http {
        status: Option<u16>,
        message: String,
    },
    /// 開いたあとにファイルが置き換えられた。開き直すと新しい中身を読める。
    #[cfg(feature = "http")]
    Modified,
}

/// クエリ関連で発生するエラー。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum QueryError {
    /// クエリ演算子のパラメータが不正であることを示す。
    InvalidParameter(&'static str),

    /// [`Source`](crate::Source) 実装側で発生した読み取りエラー。
    SourceRead(String),

    /// [`Query::try_filter_map`](crate::query::Query::try_filter_map) などの変換処理で発生したエラー。
    Transform(String),

    /// [`CancellationToken`](crate::CancellationToken) によりキャンセルされた。
    Cancelled,
}

/// Geometry 関連で発生するエラー。
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum GeometryError {
    /// 緯度が有効範囲外であることを表す。
    LatitudeOutOfRange { latitude: f64 },

    /// 経度が有効範囲外であることを表す。
    LongitudeOutOfRange { longitude: f64 },

    /// 高度が有効範囲外であることを表す。
    AltitudeOutOfRange { altitude: f64 },

    /// Solid が watertight ではないことを表す。
    SolidNotWatertight {
        /// 問題のあるエッジの数（奇数回しか出現しなかったエッジの数）
        open_edge_count: usize,
    },

    ///半径が負であることを表す
    RadiusNegative { radius: f64 },

    /// 許容誤差が負または非有限数であることを表す。
    EpsilonOutOfRange { epsilon: f64 },

    /// 高度方向インデックス `f` が、指定されたズームレベルに対して有効範囲外であることを示す。
    FractionalFOutOfRange { z: u8, f: f64 },

    /// X 方向インデックスが、指定されたズームレベルに対して有効範囲外であることを示す。
    FractionalXOutOfRange { z: u8, x: f64 },

    /// Y 方向インデックスが、指定されたズームレベルに対して有効範囲外であることを示す。
    FractionalYOutOfRange { z: u8, y: f64 },

    ///存在しない標準地域メッシュが挿入されたことを示す
    RegionmeshNotExist { index: u32 },

    /// GeoJSON の Position の要素数が足りないことを示す。経度と緯度の 2 要素が必要。
    PositionTooShort { len: usize },

    /// Polygon のリングを構成する頂点が 3 未満であることを示す。
    PolygonTooFewVertices { count: usize },

    /// Polygon の面積が 0（または許容誤差以下）であることを示す。
    PolygonZeroArea,

    /// Polygon のリングが自己交差していることを示す。
    PolygonSelfIntersecting,

    /// GeoJSON の Polygon の穴が外周の内側に収まっていないことを示す。`index` は内周リングの位置（0 始まり）。
    HoleOutsideExterior { index: usize },

    /// 複数の Polygon を扱う操作で、基準の Polygon と同一平面上にない要素があることを示す。`index` は入力配列内の位置（0 始まり）。
    PolygonNotCoplanar { index: usize },

    /// DEM の標高の個数 `count` が、格子の大きさ `width` × `height` と一致しないことを示す。
    DemSizeMismatch {
        width: usize,
        height: usize,
        count: usize,
    },

    /// XML として読めないことを示す。依存クレートの型を公開しないよう、内容は文字列で持つ。
    #[cfg(feature = "unstable")]
    InvalidXml { message: String },
}

/// [`SpatialId`](crate::SpatialId) 関連で発生するエラー。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum SpatialIdError {
    /// ズームレベルが有効範囲（0..=30）外であることを示す。
    ZOutOfRange { z: u8 },

    /// ある操作に対して、現在のズームレベルと要求されたズームレベルの上下関係が不正であることを示す。
    ///
    /// たとえば、より深いズームレベルを要求する操作に対して浅いズームレベルを指定した場合などに使う。
    ZoomLevelTransitionOutOfRange { current_z: u8, target_z: u8 },

    /// 高度方向インデックス `f` が、指定されたズームレベルに対して有効範囲外であることを示す。
    FOutOfRange { z: u8, f: i32 },

    /// X 方向インデックスが、指定されたズームレベルに対して有効範囲外であることを示す。
    XOutOfRange { z: u8, x: u32 },

    /// Y 方向インデックスが、指定されたズームレベルに対して有効範囲外であることを示す。
    YOutOfRange { z: u8, y: u32 },

    /// 時間方向が0-u64::MAX的有効範囲外であることを示す。
    /// 0=<i×t=<u64::MAXを満たす必要がある
    TOutOfRange { i: u64, t: u64 },

    /// 時間間隔 `i` に 0 を指定した場合のエラー。
    TIntervalError { i: u64 },
    /// 文字列表現を空間IDとして解釈できないことを示す。
    ParseSpatialIdFormat { kind: &'static str, input: String },

    /// 祖先として渡された ID が、対象の ID を包含していないことを示す。
    NotAncestor,
}

impl From<GeometryError> for Error {
    fn from(value: GeometryError) -> Self {
        Self::Geometry(value)
    }
}

impl From<SpatialIdError> for Error {
    fn from(value: SpatialIdError) -> Self {
        Self::SpatialId(value)
    }
}

impl From<QueryError> for Error {
    fn from(value: QueryError) -> Self {
        Self::Query(value)
    }
}

#[cfg(any(feature = "disk", feature = "http"))]
impl From<StorageError> for Error {
    fn from(value: StorageError) -> Self {
        Self::Storage(value)
    }
}

#[cfg(feature = "disk")]
impl From<std::io::Error> for StorageError {
    fn from(err: std::io::Error) -> Self {
        Self::Io {
            kind: err.kind(),
            message: alloc::format!("{err}"),
        }
    }
}

#[cfg(feature = "http")]
impl From<reqwest::Error> for StorageError {
    fn from(err: reqwest::Error) -> Self {
        Self::Http {
            status: err.status().map(|status| status.as_u16()),
            message: alloc::format!("{err}"),
        }
    }
}

/// 時間 API は `interval` を `impl TryInto<Interval>` で受けるため、`Error: From<変換エラー>`
/// を要求する。[`Interval`](crate::Interval) をそのまま渡した場合の変換は恒等（失敗しない）で
/// エラー型が [`Infallible`](core::convert::Infallible) になるので、その分の橋渡しを用意する。
/// 値は存在しえないので、この関数は呼ばれない。
impl From<core::convert::Infallible> for Error {
    fn from(value: core::convert::Infallible) -> Self {
        match value {}
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::SpatialId(inner) => inner.fmt(f),
            Error::Geometry(inner) => inner.fmt(f),
            Error::Query(inner) => inner.fmt(f),
            #[cfg(any(feature = "disk", feature = "http"))]
            Error::Storage(inner) => inner.fmt(f),
        }
    }
}

impl fmt::Display for QueryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            QueryError::InvalidParameter(what) => write!(f, "invalid query parameter: {what}"),
            QueryError::SourceRead(msg) => write!(f, "source read failed: {msg}"),
            QueryError::Transform(msg) => write!(f, "query transform failed: {msg}"),
            QueryError::Cancelled => write!(f, "query execution was cancelled"),
        }
    }
}

impl fmt::Display for GeometryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GeometryError::LatitudeOutOfRange { latitude } => {
                write!(
                    f,
                    "Latitude '{}' is out of range (valid: -{max}..={max})",
                    latitude,
                    max = Coordinate::LAT_ABS_MAX
                )
            }
            GeometryError::LongitudeOutOfRange { longitude } => {
                write!(
                    f,
                    "Longitude '{}' is out of range (valid: -{max}..={max})",
                    longitude,
                    max = Coordinate::LON_ABS_MAX
                )
            }
            GeometryError::AltitudeOutOfRange { altitude } => {
                write!(
                    f,
                    "Altitude '{}' is out of range (valid: -{max}..={max})",
                    altitude,
                    max = Coordinate::ALT_ABS_MAX
                )
            }
            GeometryError::SolidNotWatertight { open_edge_count } => {
                write!(
                    f,
                    "Solid is not watertight (closed). Found {} open edges.",
                    open_edge_count
                )
            }
            GeometryError::RadiusNegative { radius } => {
                write!(f, "Radius need to be positive (radius = {}).", radius)
            }
            GeometryError::EpsilonOutOfRange { epsilon } => {
                write!(
                    f,
                    "Epsilon must be a non-negative finite number (epsilon = {})",
                    epsilon
                )
            }
            GeometryError::FractionalFOutOfRange { z, f: fv } => {
                write!(
                    f,
                    "Fractional F coordinate '{}' is out of range for ZoomLevel '{}'",
                    fv, z
                )
            }
            GeometryError::FractionalXOutOfRange { z, x } => {
                write!(
                    f,
                    "Fractional X coordinate '{}' is out of range for ZoomLevel '{}'",
                    x, z
                )
            }
            GeometryError::FractionalYOutOfRange { z, y } => {
                write!(
                    f,
                    "Fractional Y coordinate '{}' is out of range for ZoomLevel '{}'",
                    y, z
                )
            }
            GeometryError::RegionmeshNotExist { index } => {
                write!(f, "Regiomesh '{}' does not exist", index)
            }
            GeometryError::PositionTooShort { len } => {
                write!(
                    f,
                    "Position has {} elements, but at least 2 (longitude, latitude) are required",
                    len
                )
            }
            GeometryError::PolygonTooFewVertices { count } => {
                write!(
                    f,
                    "Polygon ring requires at least 3 distinct vertices, got {}",
                    count
                )
            }
            GeometryError::PolygonZeroArea => {
                write!(f, "Polygon has zero area")
            }
            GeometryError::PolygonSelfIntersecting => {
                write!(f, "Polygon ring is self-intersecting")
            }
            GeometryError::HoleOutsideExterior { index } => {
                write!(f, "Polygon hole {} is not inside the exterior ring", index)
            }
            GeometryError::PolygonNotCoplanar { index } => {
                write!(
                    f,
                    "Polygon at index {} is not coplanar with the base polygon",
                    index
                )
            }
            GeometryError::DemSizeMismatch {
                width,
                height,
                count,
            } => {
                write!(
                    f,
                    "DEM has {} altitudes, but a {} x {} grid requires width * height",
                    count, width, height
                )
            }
            #[cfg(feature = "unstable")]
            GeometryError::InvalidXml { message } => write!(f, "invalid XML: {}", message),
        }
    }
}

impl fmt::Display for SpatialIdError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SpatialIdError::ZOutOfRange { z } => {
                write!(f, "ZoomLevel '{}' is out of range (valid: 0..=30)", z)
            }
            SpatialIdError::ZoomLevelTransitionOutOfRange {
                current_z,
                target_z,
            } => {
                write!(
                    f,
                    "Target zoom level '{}' is invalid for current zoom level '{}'",
                    target_z, current_z
                )
            }
            SpatialIdError::FOutOfRange { z, f: fv } => {
                write!(
                    f,
                    "F coordinate '{}' is out of range for ZoomLevel '{}'",
                    fv, z
                )
            }
            SpatialIdError::XOutOfRange { z, x } => {
                write!(
                    f,
                    "X coordinate '{}' is out of range for ZoomLevel '{}'",
                    x, z
                )
            }
            SpatialIdError::YOutOfRange { z, y } => {
                write!(
                    f,
                    "Y coordinate '{}' is out of range for ZoomLevel '{}'",
                    y, z
                )
            }
            SpatialIdError::TOutOfRange { i, t } => {
                write!(f, "i × t overflows u64 (i={}, t={}).", i, t)
            }
            SpatialIdError::TIntervalError { i } => {
                write!(
                    f,
                    "Time interval i is must u64::MAX or 86400 or 3600 or 60 or 1 (i={}).",
                    i
                )
            }
            SpatialIdError::ParseSpatialIdFormat { kind, input } => {
                write!(f, "{} '{}' has invalid display format", kind, input)
            }
            SpatialIdError::NotAncestor => {
                write!(f, "the given ancestor does not contain the target ID")
            }
        }
    }
}

#[cfg(any(feature = "disk", feature = "http"))]
impl fmt::Display for StorageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StorageError::Io { message, .. } => write!(f, "I/O error: {message}"),
            StorageError::Corrupt => write!(f, "corrupt file"),
            StorageError::WorkerStopped => write!(f, "disk I/O worker stopped"),
            StorageError::Incompatible => write!(f, "incompatible file version or value type"),
            StorageError::Locked => write!(f, "file is locked by another handle"),
            StorageError::ValueTooLarge => write!(f, "value is too large"),
            #[cfg(feature = "http")]
            StorageError::Http { message, .. } => write!(f, "HTTP error: {message}"),
            #[cfg(feature = "http")]
            StorageError::Modified => write!(f, "file was modified after it was opened"),
        }
    }
}

impl error::Error for Error {}

impl error::Error for GeometryError {}

impl error::Error for SpatialIdError {}

impl error::Error for QueryError {}

#[cfg(any(feature = "disk", feature = "http"))]
impl error::Error for StorageError {}
