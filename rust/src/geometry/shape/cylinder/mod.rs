use alloc::vec::Vec;

pub mod impls;
#[cfg(test)]
mod tests;
use core::f64::consts::PI;

use crate::{
    Coordinate, Epsilon, Error, GeometryError, Polygon, Solid, Vec3, Vec3Ecef, WGS84_A, ZoomLevel,
};

/// 円柱の円周を近似する多角形の頂点数。
pub(crate) const DIVIDE_NUM: u32 = 57;
#[derive(Debug, Clone, Copy, PartialEq)]
/// 3次元空間における円柱を表す型。
///
/// 中心線及び半径によって定義される立体的な領域を表現する。
///
/// ![円柱][cylinder]
#[doc = doc_image!("cylinder", "rust/docs/images/cylinder.jpg")]
pub struct Cylinder {
    start: Coordinate,
    end: Coordinate,
    radius_m: f64,
}

impl Cylinder {
    pub fn new(start: Coordinate, end: Coordinate, radius_m: f64) -> Result<Self, Error> {
        if radius_m > 0.0 {
            Ok(Cylinder {
                start,
                end,
                radius_m,
            })
        } else {
            Err(GeometryError::RadiusNegative { radius: radius_m }.into())
        }
    }

    /// 中心線の始点を返す。
    pub fn start(&self) -> Coordinate {
        self.start
    }

    /// 中心線の終点を返す。
    pub fn end(&self) -> Coordinate {
        self.end
    }

    /// 半径（メートル）を返す。
    pub fn radius_m(&self) -> f64 {
        self.radius_m
    }

    /// 中心線の長さが許容誤差（[`Epsilon::DEFAULT`]）未満で、[Cylinder]を円盤とみなすかを返す。
    ///
    /// このとき上面と底面の頂点が座標上で一致し、側面の [Polygon] が作れない。
    pub(crate) fn is_flat(&self) -> bool {
        self.start.distance(&self.end) < Epsilon::DEFAULT.as_meters()
    }

    /// 高さが 0 またはほぼ 0 の [Cylinder] を、始点を中心とする円盤として近似した [Polygon] を返す。
    ///
    /// 円盤の法線は中心線の向きとする。始点と終点が一致して向きが定まらない場合は、
    /// 始点における鉛直方向（楕円体の法線）とし、水平な円盤になる。
    ///
    /// 中心線の向きを ECEF 座標の差で求めると、地球規模の座標値に対して差が小さすぎて桁落ちする。
    /// そのため始点の局所座標系（東・北・上）で、緯度・経度・高度の差から求める。
    pub(crate) fn rough_disk(&self, divide_num: u32) -> Polygon {
        let center: Vec3Ecef = self.start.into();
        let (sin_lat, cos_lat) = libm::sincos(self.start.latitude().to_radians());
        let (sin_lon, cos_lon) = libm::sincos(self.start.longitude().to_radians());
        let east = Vec3Ecef::new(-sin_lon, cos_lon, 0.0);
        let north = Vec3Ecef::new(-sin_lat * cos_lon, -sin_lat * sin_lon, cos_lat);
        let up = Vec3Ecef::new(cos_lat * cos_lon, cos_lat * sin_lon, sin_lat);

        // 経度の差は日付変更線をまたぐ場合に備えて [-180, 180] に収める。
        let mut d_lon = self.end.longitude() - self.start.longitude();
        if d_lon > 180.0 {
            d_lon -= 360.0;
        } else if d_lon < -180.0 {
            d_lon += 360.0;
        }
        // 向きだけが必要なため、子午線方向・東西方向とも半径は WGS84_A で近似する。
        let d_east = d_lon.to_radians() * WGS84_A * cos_lat;
        let d_north = (self.end.latitude() - self.start.latitude()).to_radians() * WGS84_A;
        let d_up = self.end.altitude() - self.start.altitude();
        let axis = east.scale(d_east) + north.scale(d_north) + up.scale(d_up);
        let normal = if axis.norm_squared() > 0.0 { axis } else { up };
        let basis = normal
            .create_orthonormal_basis()
            .map(|v| v.scale(self.radius_m));
        let vertices = (0..divide_num).map(|i| {
            let theta = 2.0 * PI * i as f64 / divide_num as f64;
            let v = center + basis[0].scale(libm::cos(theta)) + basis[1].scale(libm::sin(theta));
            Coordinate::try_from(v).unwrap()
        });
        Polygon::new_epsilon(vertices, Epsilon::ZERO).unwrap()
    }

    /// [Cylinder]を近似した[Solid]を作成する関数
    pub(crate) fn rough_solid(&self) -> Solid {
        let polygons = self.rough_surfaces_without_z().collect();
        Solid::new_epsilon(polygons, Epsilon::ZERO).unwrap()
    }

    /// [Cylinder]を近似した立体の表面を、ズームレベルを指定せずに[Polygon]として返す関数
    pub(crate) fn rough_surfaces_without_z(&self) -> impl Iterator<Item = Polygon> {
        let vecs: [Vec3Ecef; 2] = [self.start.into(), self.end.into()];
        let vec_n = vecs[1] - vecs[0];
        let basis = vec_n
            .create_orthonormal_basis()
            .map(|v| v.scale(self.radius_m));
        let divide_num = DIVIDE_NUM;
        let vertices: Vec<_> = (0..divide_num)
            .map(|i| {
                let theta = 2.0 * PI * i as f64 / divide_num as f64;
                let v = basis[0].scale(libm::cos(theta)) + basis[1].scale(libm::sin(theta));
                [vecs[0] + v, vecs[1] + v]
            })
            .collect();

        // 共有頂点は同じ Vec3 から計算されビット単位で一致するため、許容誤差は不要。
        // DEFAULT を使うと許容誤差より細い円柱が縮退して面が消える。
        let to_coord = |v: Vec3Ecef| Coordinate::try_from(v).unwrap();

        // 側面の頂点リスト（イテレータ）を作成
        let side_surfaces = (0..divide_num).map(|i| {
            let next_i = (i + 1) % divide_num;
            let v_curr = vertices[i as usize];
            let v_next = vertices[next_i as usize];

            Polygon::new_epsilon(
                [
                    to_coord(v_curr[0]),
                    to_coord(v_next[0]),
                    to_coord(v_next[1]),
                    to_coord(v_curr[1]),
                ],
                Epsilon::ZERO,
            )
            .unwrap()
        });

        // 側面を全て集める
        #[allow(clippy::needless_collect)]
        let mut raw_surfaces: Vec<Polygon> = side_surfaces.collect();

        // 底面
        raw_surfaces.push(
            Polygon::new_epsilon(vertices.iter().rev().map(|v| to_coord(v[0])), Epsilon::ZERO)
                .unwrap(),
        );
        // 上面
        raw_surfaces.push(
            Polygon::new_epsilon(vertices.iter().map(|v| to_coord(v[1])), Epsilon::ZERO).unwrap(),
        );

        raw_surfaces.into_iter()
    }
    /// [Cylinder]を近似した立体の表面を、ズームレベルを指定してに[Polygon]として返す関数
    ///
    /// 高さが 0 またはほぼ 0 の場合は、円盤を表す [Polygon] を1つだけ返す。
    pub fn rough_surfaces_with_z(&self, z: ZoomLevel) -> impl Iterator<Item = Polygon> {
        let divide_num = DIVIDE_NUM.max(
            (self.radius_m * PI / (libm::pow(2.0, (25 - u8::from(z) as i16) as f64) * 3.0)) as u32,
        );
        if self.is_flat() {
            return alloc::vec![self.rough_disk(divide_num)].into_iter();
        }
        let vecs: [Vec3Ecef; 2] = [self.start.into(), self.end.into()];
        let vec_n = vecs[1] - vecs[0];
        let basis = vec_n
            .create_orthonormal_basis()
            .map(|v| v.scale(self.radius_m));
        let vertices: Vec<_> = (0..divide_num)
            .map(|i| {
                let theta = 2.0 * PI * i as f64 / divide_num as f64;
                let v = basis[0].scale(libm::cos(theta)) + basis[1].scale(libm::sin(theta));
                [vecs[0] + v, vecs[1] + v]
            })
            .collect();

        // 共有頂点は同じ Vec3 から計算されビット単位で一致するため、許容誤差は不要。
        // DEFAULT を使うと許容誤差より細い円柱が縮退して面が消える。
        let to_coord = |v: Vec3Ecef| Coordinate::try_from(v).unwrap();

        // 側面の頂点リスト（イテレータ）を作成
        let side_surfaces = (0..divide_num).map(|i| {
            let next_i = (i + 1) % divide_num;
            let v_curr = vertices[i as usize];
            let v_next = vertices[next_i as usize];

            Polygon::new_epsilon(
                [
                    to_coord(v_curr[0]),
                    to_coord(v_next[0]),
                    to_coord(v_next[1]),
                    to_coord(v_curr[1]),
                ],
                Epsilon::ZERO,
            )
            .unwrap()
        });

        // 側面を全て集める
        #[allow(clippy::needless_collect)]
        let mut raw_surfaces: Vec<Polygon> = side_surfaces.collect();

        // 底面
        raw_surfaces.push(
            Polygon::new_epsilon(vertices.iter().rev().map(|v| to_coord(v[0])), Epsilon::ZERO)
                .unwrap(),
        );
        // 上面
        raw_surfaces.push(
            Polygon::new_epsilon(vertices.iter().map(|v| to_coord(v[1])), Epsilon::ZERO).unwrap(),
        );

        raw_surfaces.into_iter()
    }
}
