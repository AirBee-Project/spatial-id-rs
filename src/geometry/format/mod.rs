//! 地理空間データのフォーマット。

#[cfg(feature = "unstable")]
mod dem;
#[cfg(feature = "geojson")]
mod geojson;
#[cfg(feature = "unstable")]
pub mod plateau;
#[cfg(feature = "unstable")]
pub(crate) mod regionmesh;

#[cfg(feature = "unstable")]
pub use dem::Dem;
#[cfg(feature = "unstable")]
pub use regionmesh::RegionMesh;
