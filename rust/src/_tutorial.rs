#![doc = include_str!("../docs/tutorial/00_index.md")]

#[doc = include_str!("../docs/tutorial/01_spatial_id.md")]
#[doc = doc_image!("spatial_id_grid", "rust/docs/tutorial/images/spatial_id_grid.jpg")]
#[doc = doc_image!("spatial_id_parent", "rust/docs/tutorial/images/spatial_id_parent.jpg")]
#[doc = doc_image!("spatial_id_children", "rust/docs/tutorial/images/spatial_id_children.jpg")]
#[doc = doc_image!("spatial_id_neighbors", "rust/docs/tutorial/images/spatial_id_neighbors.jpg")]
#[doc = doc_image!("spatial_id_range", "rust/docs/tutorial/images/spatial_id_range.jpg")]
#[doc = doc_image!("spatial_id_range_move", "rust/docs/tutorial/images/spatial_id_range_move.jpg")]
pub mod _01_spatial_id {}

#[doc = include_str!("../docs/tutorial/02_collection.md")]
#[doc = doc_image!("collection_get", "rust/docs/tutorial/images/collection_get.jpg")]
#[doc = doc_image!("query_merge", "rust/docs/images/query_merge.jpg")]
#[doc = doc_image!("query_intersection", "rust/docs/images/query_intersection.jpg")]
#[doc = doc_image!("query_difference", "rust/docs/images/query_difference.jpg")]
pub mod _02_collection {}

#[doc = include_str!("../docs/tutorial/03_query.md")]
#[doc = doc_image!("riskmap_result", "docs/images/riskmap_result.jpg")]
#[doc = doc_image!("query_shift_x", "rust/docs/images/query_shift_x.jpg")]
#[doc = doc_image!("query_extrude_f", "rust/docs/images/query_extrude_f.jpg")]
#[doc = doc_image!("query_falloff_x", "rust/docs/images/query_falloff_x.jpg")]
#[doc = doc_image!("query_zoom_out", "rust/docs/images/query_zoom_out.jpg")]
#[doc = doc_image!("query_merge", "rust/docs/images/query_merge.jpg")]
#[doc = doc_image!("query_intersection", "rust/docs/images/query_intersection.jpg")]
#[doc = doc_image!("query_difference", "rust/docs/images/query_difference.jpg")]
pub mod _03_query {}

#[doc = include_str!("../docs/tutorial/04_geometry.md")]
#[doc = doc_image!("sphere_cover", "docs/images/sphere_cover.jpg")]
#[doc = doc_image!("point_cover", "docs/images/point_cover.jpg")]
#[doc = doc_image!("line_cover", "docs/images/line_cover.jpg")]
#[doc = doc_image!("triangle_cover", "docs/images/triangle_cover.jpg")]
#[doc = doc_image!("polygon_cover", "docs/images/polygon_cover.jpg")]
#[doc = doc_image!("solid_cover", "docs/images/solid_cover.jpg")]
#[doc = doc_image!("solid_cover_range", "rust/docs/images/solid_cover_range.jpg")]
#[doc = doc_image!("cylinder_cover", "docs/images/cylinder_cover.jpg")]
#[doc = doc_image!("tube_cover", "docs/images/tube_cover.jpg")]
#[doc = doc_image!("geojson_cover", "docs/images/geojson_cover.jpg")]
#[doc = doc_image!("geometry_ecef", "rust/docs/tutorial/images/geometry_ecef.jpg")]
#[doc = doc_image!("geometry_fractional_id", "rust/docs/tutorial/images/geometry_fractional_id.jpg")]
#[doc = doc_image!("geometry_triangle_divide", "rust/docs/tutorial/images/geometry_triangle_divide.jpg")]
pub mod _04_geometry {}
