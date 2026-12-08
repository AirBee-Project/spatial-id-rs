//! `spatial_id::geometry` の図形検証・分解・空間 ID 変換を JS から使えるようにする。
//!
//! 座標は `[lat0, lon0, alt0, lat1, lon1, alt1, ...]` のフラットな `f64` 列で受け渡し、
//! 複数のポリゴンは頂点数の配列 `ring_lens` で区切る。

use crate::codec::encode_ids;
use js_sys::{Array, Float64Array, Object, Reflect, Uint32Array};
use spatial_id::geometry::{
    Coordinate, CoverRangeIds, CoverSingleIds, Cylinder, Epsilon, ExpandTriangles, GeometryError,
    Line, Polygon, Solid, Sphere, Triangle, Tube,
};
use spatial_id::{Error, SpatialIdError, ZoomLevel};
use wasm_bindgen::prelude::*;

fn set_prop(obj: &Object, key: &str, value: JsValue) {
    let _ = Reflect::set(obj, &JsValue::from_str(key), &value);
}

fn to_structured_error(err: Error) -> JsValue {
    let obj = Object::new();
    match err {
        Error::Geometry(g) => {
            set_prop(&obj, "domain", JsValue::from_str("geometry"));
            match g {
                GeometryError::LatitudeOutOfRange { latitude } => {
                    set_prop(&obj, "kind", JsValue::from_str("LatitudeOutOfRange"));
                    set_prop(&obj, "latitude", JsValue::from_f64(latitude));
                }
                GeometryError::LongitudeOutOfRange { longitude } => {
                    set_prop(&obj, "kind", JsValue::from_str("LongitudeOutOfRange"));
                    set_prop(&obj, "longitude", JsValue::from_f64(longitude));
                }
                GeometryError::AltitudeOutOfRange { altitude } => {
                    set_prop(&obj, "kind", JsValue::from_str("AltitudeOutOfRange"));
                    set_prop(&obj, "altitude", JsValue::from_f64(altitude));
                }
                GeometryError::SolidNotWatertight { open_edge_count } => {
                    set_prop(&obj, "kind", JsValue::from_str("SolidNotWatertight"));
                    set_prop(
                        &obj,
                        "openEdgeCount",
                        JsValue::from_f64(open_edge_count as f64),
                    );
                }
                GeometryError::RadiusNegative { radius } => {
                    set_prop(&obj, "kind", JsValue::from_str("RadiusNegative"));
                    set_prop(&obj, "radius", JsValue::from_f64(radius));
                }
                GeometryError::EpsilonOutOfRange { epsilon } => {
                    set_prop(&obj, "kind", JsValue::from_str("EpsilonOutOfRange"));
                    set_prop(&obj, "epsilon", JsValue::from_f64(epsilon));
                }
                GeometryError::FractionalFOutOfRange { z, f } => {
                    set_prop(&obj, "kind", JsValue::from_str("FractionalFOutOfRange"));
                    set_prop(&obj, "z", JsValue::from_f64(z as f64));
                    set_prop(&obj, "f", JsValue::from_f64(f));
                }
                GeometryError::FractionalXOutOfRange { z, x } => {
                    set_prop(&obj, "kind", JsValue::from_str("FractionalXOutOfRange"));
                    set_prop(&obj, "z", JsValue::from_f64(z as f64));
                    set_prop(&obj, "x", JsValue::from_f64(x));
                }
                GeometryError::FractionalYOutOfRange { z, y } => {
                    set_prop(&obj, "kind", JsValue::from_str("FractionalYOutOfRange"));
                    set_prop(&obj, "z", JsValue::from_f64(z as f64));
                    set_prop(&obj, "y", JsValue::from_f64(y));
                }
                GeometryError::PolygonTooFewVertices { count } => {
                    set_prop(&obj, "kind", JsValue::from_str("PolygonTooFewVertices"));
                    set_prop(&obj, "count", JsValue::from_f64(count as f64));
                }
                GeometryError::PolygonZeroArea => {
                    set_prop(&obj, "kind", JsValue::from_str("PolygonZeroArea"));
                }
                GeometryError::PolygonSelfIntersecting => {
                    set_prop(&obj, "kind", JsValue::from_str("PolygonSelfIntersecting"));
                }
                other => return JsError::new(&other.to_string()).into(),
            }
        }
        Error::SpatialId(s) => {
            set_prop(&obj, "domain", JsValue::from_str("spatial-id"));
            match s {
                SpatialIdError::ZOutOfRange { z } => {
                    set_prop(&obj, "kind", JsValue::from_str("ZOutOfRange"));
                    set_prop(&obj, "z", JsValue::from_f64(z as f64));
                }
                SpatialIdError::FOutOfRange { z, f } => {
                    set_prop(&obj, "kind", JsValue::from_str("FOutOfRange"));
                    set_prop(&obj, "z", JsValue::from_f64(z as f64));
                    set_prop(&obj, "f", JsValue::from_f64(f as f64));
                }
                SpatialIdError::XOutOfRange { z, x } => {
                    set_prop(&obj, "kind", JsValue::from_str("XOutOfRange"));
                    set_prop(&obj, "z", JsValue::from_f64(z as f64));
                    set_prop(&obj, "x", JsValue::from_f64(x as f64));
                }
                SpatialIdError::YOutOfRange { z, y } => {
                    set_prop(&obj, "kind", JsValue::from_str("YOutOfRange"));
                    set_prop(&obj, "z", JsValue::from_f64(z as f64));
                    set_prop(&obj, "y", JsValue::from_f64(y as f64));
                }
                other => return JsError::new(&other.to_string()).into(),
            }
        }
        other => return JsError::new(&other.to_string()).into(),
    }
    obj.into()
}

fn decode_coords(coords: &[f64]) -> Result<Vec<Coordinate>, JsValue> {
    let (chunks, remainder) = coords.as_chunks::<3>();
    if !remainder.is_empty() {
        return Err(JsError::new("coordinates length must be a multiple of 3").into());
    }
    chunks
        .iter()
        .map(|&[lat, lon, alt]| Coordinate::new(lat, lon, alt).map_err(to_structured_error))
        .collect()
}

fn encode_coords<'a>(coords: impl IntoIterator<Item = &'a Coordinate>) -> Vec<f64> {
    let mut out = Vec::new();
    for c in coords {
        out.extend([c.latitude(), c.longitude(), c.altitude()]);
    }
    out
}

fn decode_polygons(coords: &[f64], ring_lens: &[u32]) -> Result<Vec<Polygon>, JsValue> {
    let all = decode_coords(coords)?;
    let mut offset = 0usize;
    let mut polygons = Vec::with_capacity(ring_lens.len());
    for &len in ring_lens {
        let len = len as usize;
        let end = offset
            .checked_add(len)
            .ok_or_else(|| JsError::new("ring length overflow"))?;
        if end > all.len() {
            return Err(JsError::new("ring_lens exceeds coordinates length").into());
        }
        let polygon = Polygon::new_epsilon(all[offset..end].iter().copied(), Epsilon::ZERO)
            .map_err(to_structured_error)?;
        polygons.push(polygon);
        offset = end;
    }
    Ok(polygons)
}

fn decode_solid(coords: &[f64], ring_lens: &[u32], epsilon_m: f64) -> Result<Solid, JsValue> {
    let epsilon = Epsilon::from_meters(epsilon_m).map_err(to_structured_error)?;
    let polygons = decode_polygons(coords, ring_lens)?;
    Solid::new_epsilon(polygons, epsilon).map_err(to_structured_error)
}

#[wasm_bindgen(js_name = geometryLineCoverSingleIds)]
pub fn geometry_line_cover_single_ids(coords: &[f64], z: u8) -> Result<Vec<f64>, JsValue> {
    let pts = decode_coords(coords)?;
    let [a, b]: [Coordinate; 2] = pts
        .try_into()
        .map_err(|_| JsError::new("line requires 2 coordinates"))?;
    let line = Line::new([a, b]);
    let ids = line.cover_single_ids(z).map_err(to_structured_error)?;
    Ok(encode_ids(ids))
}

#[wasm_bindgen(js_name = geometryTriangleArea)]
pub fn geometry_triangle_area(coords: &[f64]) -> Result<f64, JsValue> {
    let pts = decode_coords(coords)?;
    let pts: [Coordinate; 3] = pts
        .try_into()
        .map_err(|_| JsError::new("triangle requires 3 coordinates"))?;
    Ok(Triangle::new(pts).area())
}

#[wasm_bindgen(js_name = geometryTriangleCoverSingleIds)]
pub fn geometry_triangle_cover_single_ids(coords: &[f64], z: u8) -> Result<Vec<f64>, JsValue> {
    let pts = decode_coords(coords)?;
    let pts: [Coordinate; 3] = pts
        .try_into()
        .map_err(|_| JsError::new("triangle requires 3 coordinates"))?;
    let triangle = Triangle::new(pts);
    let ids = triangle.cover_single_ids(z).map_err(to_structured_error)?;
    Ok(encode_ids(ids))
}

#[wasm_bindgen(js_name = geometryPolygonCreate)]
pub fn geometry_polygon_create(coords: &[f64], epsilon_m: f64) -> Result<Vec<f64>, JsValue> {
    let epsilon = Epsilon::from_meters(epsilon_m).map_err(to_structured_error)?;
    let pts = decode_coords(coords)?;
    let polygon = Polygon::new_epsilon(pts, epsilon).map_err(to_structured_error)?;
    Ok(encode_coords(polygon.vertices()))
}

#[wasm_bindgen(js_name = geometryPolygonExpandTriangles)]
pub fn geometry_polygon_expand_triangles(coords: &[f64]) -> Result<Vec<f64>, JsValue> {
    let pts = decode_coords(coords)?;
    let polygon = Polygon::new_epsilon(pts, Epsilon::ZERO).map_err(to_structured_error)?;
    let mut out = Vec::new();
    for tri in polygon.expand_triangles() {
        for c in tri.points() {
            out.extend([c.latitude(), c.longitude(), c.altitude()]);
        }
    }
    Ok(out)
}

#[wasm_bindgen(js_name = geometryPolygonCoverSingleIds)]
pub fn geometry_polygon_cover_single_ids(coords: &[f64], z: u8) -> Result<Vec<f64>, JsValue> {
    let pts = decode_coords(coords)?;
    let polygon = Polygon::new_epsilon(pts, Epsilon::ZERO).map_err(to_structured_error)?;
    let ids = polygon.cover_single_ids(z).map_err(to_structured_error)?;
    Ok(encode_ids(ids))
}

#[wasm_bindgen(js_name = geometrySolidValidate)]
pub fn geometry_solid_validate(
    coords: &[f64],
    ring_lens: &[u32],
    epsilon_m: f64,
) -> Result<(), JsValue> {
    let _ = decode_solid(coords, ring_lens, epsilon_m)?;
    Ok(())
}

#[wasm_bindgen(js_name = geometrySolidCoverSingleIds)]
pub fn geometry_solid_cover_single_ids(
    coords: &[f64],
    ring_lens: &[u32],
    epsilon_m: f64,
    z: u8,
) -> Result<Vec<f64>, JsValue> {
    let solid = decode_solid(coords, ring_lens, epsilon_m)?;
    let ids = solid.cover_single_ids(z).map_err(to_structured_error)?;
    Ok(encode_ids(ids))
}

#[wasm_bindgen(js_name = geometrySolidCoverRangeIds)]
pub fn geometry_solid_cover_range_ids(
    coords: &[f64],
    ring_lens: &[u32],
    epsilon_m: f64,
    z: u8,
) -> Result<Vec<f64>, JsValue> {
    let solid = decode_solid(coords, ring_lens, epsilon_m)?;
    let ids = solid.cover_range_ids(z).map_err(to_structured_error)?;
    Ok(encode_ids(ids))
}

#[wasm_bindgen(js_name = geometrySphereCoverSingleIds)]
pub fn geometry_sphere_cover_single_ids(
    lat: f64,
    lon: f64,
    alt: f64,
    radius_m: f64,
    z: u8,
) -> Result<Vec<f64>, JsValue> {
    let center = Coordinate::new(lat, lon, alt).map_err(to_structured_error)?;
    let sphere = Sphere::new(center, radius_m).map_err(to_structured_error)?;
    let ids = sphere.cover_single_ids(z).map_err(to_structured_error)?;
    Ok(encode_ids(ids))
}

fn decode_cylinder(coords: &[f64], radius_m: f64) -> Result<Cylinder, JsValue> {
    let pts = decode_coords(coords)?;
    let [start, end]: [Coordinate; 2] = pts
        .try_into()
        .map_err(|_| JsError::new("cylinder requires 2 coordinates"))?;
    Cylinder::new(start, end, radius_m).map_err(to_structured_error)
}

#[wasm_bindgen(js_name = geometryCylinderRoughSurfacesWithZ)]
pub fn geometry_cylinder_rough_surfaces_with_z(
    coords: &[f64],
    radius_m: f64,
    z: u8,
) -> Result<Array, JsValue> {
    let zoom = ZoomLevel::new(z).map_err(to_structured_error)?;
    let cylinder = decode_cylinder(coords, radius_m)?;

    let mut out_coords = Vec::new();
    let mut ring_lens = Vec::new();
    for polygon in cylinder.rough_surfaces_with_z(zoom) {
        let verts = polygon.vertices();
        ring_lens.push(verts.len() as u32);
        for c in verts {
            out_coords.extend([c.latitude(), c.longitude(), c.altitude()]);
        }
    }
    Ok(Array::of2(
        &Float64Array::from(out_coords.as_slice()),
        &Uint32Array::from(ring_lens.as_slice()),
    ))
}

#[wasm_bindgen(js_name = geometryCylinderCoverSingleIds)]
pub fn geometry_cylinder_cover_single_ids(
    coords: &[f64],
    radius_m: f64,
    z: u8,
) -> Result<Vec<f64>, JsValue> {
    let cylinder = decode_cylinder(coords, radius_m)?;
    let ids = cylinder.cover_single_ids(z).map_err(to_structured_error)?;
    Ok(encode_ids(ids))
}

#[wasm_bindgen(js_name = geometryCylinderCoverRangeIds)]
pub fn geometry_cylinder_cover_range_ids(
    coords: &[f64],
    radius_m: f64,
    z: u8,
) -> Result<Vec<f64>, JsValue> {
    let cylinder = decode_cylinder(coords, radius_m)?;
    let ids = cylinder.cover_range_ids(z).map_err(to_structured_error)?;
    Ok(encode_ids(ids))
}

#[wasm_bindgen(js_name = geometryTubeCoverSingleIds)]
pub fn geometry_tube_cover_single_ids(
    coords: &[f64],
    radius_m: f64,
    z: u8,
) -> Result<Vec<f64>, JsValue> {
    let pts = decode_coords(coords)?;
    let tube = Tube::new(pts, radius_m).map_err(to_structured_error)?;
    let ids = tube.cover_single_ids(z).map_err(to_structured_error)?;
    Ok(encode_ids(ids))
}
