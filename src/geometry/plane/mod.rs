use alloc::vec::Vec;

use crate::{Coordinate, Error, GeometryError, Vec2, Vec3, Vec3Ecef};

/// 3 次元空間（ECEF）内の平面と、その上の 2 次元直交座標系。
///
/// `u` と `v` は直交する単位ベクトルなので、平面上の距離と面積は 2 次元座標でも保たれる。
pub(crate) struct PlaneFrame {
    origin: Vec3Ecef,
    normal: Vec3Ecef,
    u: Vec3Ecef,
    v: Vec3Ecef,
}

impl PlaneFrame {
    /// `vertices` が張る平面の座標系と、その座標系へ投影した `vertices` を返す。
    ///
    /// 原点は `vertices[0]` になる。`vertices` が `eps` 以内で 1 点または一直線に縮退している場合は
    /// [`GeometryError::PolygonZeroArea`] を返す。
    pub(crate) fn with_projected(
        vertices: &[Coordinate],
        eps: f64,
    ) -> Result<(Self, Vec<Vec2>), Error> {
        let origin = Vec3Ecef::from(vertices[0]);
        let rel: Vec<Vec3Ecef> = vertices
            .iter()
            .map(|&c| Vec3Ecef::from(c) - origin)
            .collect();
        let normal = Self::normal(&rel, eps)?;
        let [u, v] = normal.create_orthonormal_basis();
        let frame = Self {
            origin,
            normal,
            u,
            v,
        };
        let ring = rel.iter().map(|r| frame.project_rel(r)).collect();
        Ok((frame, ring))
    }

    /// 点 `c` と平面の距離（メートル）を返す。
    pub(crate) fn distance(&self, c: Coordinate) -> f64 {
        libm::fabs((Vec3Ecef::from(c) - self.origin).dot(&self.normal))
    }

    /// 点 `c` を平面へ垂直に投影した 2 次元座標を返す。
    #[cfg(feature = "unstable")]
    pub(crate) fn project(&self, c: Coordinate) -> Vec2 {
        self.project_rel(&(Vec3Ecef::from(c) - self.origin))
    }

    /// 2 次元座標 `p` を平面上の [Coordinate] に戻す。
    #[cfg(feature = "unstable")]
    pub(crate) fn unproject(&self, p: Vec2) -> Result<Coordinate, Error> {
        Coordinate::try_from(self.origin + self.u.scale(p.x) + self.v.scale(p.y))
    }

    fn project_rel(&self, r: &Vec3Ecef) -> Vec2 {
        Vec2::new(r.dot(&self.u), r.dot(&self.v))
    }

    /// 原点からの相対位置 `rel` が張る平面の単位法線を返す。
    ///
    /// Newell の法線を優先し、面積の相殺で 0 になる場合（8 の字の自己交差など）は共線でない 3 点から求める。
    fn normal(rel: &[Vec3Ecef], eps: f64) -> Result<Vec3Ecef, Error> {
        let eps2 = eps * eps;
        let mut far_idx = 0;
        let mut max_d2 = 0.0;
        for (i, r) in rel.iter().enumerate().skip(1) {
            let d2 = r.norm_squared();
            if d2 > max_d2 {
                max_d2 = d2;
                far_idx = i;
            }
        }
        if max_d2 <= eps2 {
            return Err(GeometryError::PolygonZeroArea.into());
        }

        let axis = rel[far_idx];
        let mut perp_idx = 0;
        let mut max_h2 = 0.0;
        for (i, r) in rel.iter().enumerate() {
            let cross = axis.cross(r);
            let h2 = cross.norm_squared() / max_d2;
            if h2 > max_h2 {
                max_h2 = h2;
                perp_idx = i;
            }
        }
        if max_h2 <= eps2 {
            return Err(GeometryError::PolygonZeroArea.into());
        }

        rel.iter()
            .zip(rel.iter().cycle().skip(1))
            .fold(Vec3Ecef::new(0.0, 0.0, 0.0), |sum, (curr, next)| {
                sum + curr.cross(next)
            })
            .normalize()
            .or_else(|| axis.cross(&rel[perp_idx]).normalize())
            .ok_or_else(|| GeometryError::PolygonZeroArea.into())
    }
}
