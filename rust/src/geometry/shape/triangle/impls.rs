use alloc::vec::Vec;

use hashbrown::HashSet;

use crate::{
    Coordinate, Error, ExpandCoordinates, Line, Point, Shape, SingleId, Triangle, Vec3,
    Vec3FractionalId, geometry::traits::CoverSingleIds,
};

impl Shape for Triangle {
    fn center(&self) -> Coordinate {
        Coordinate::centroid(self.expand_coordinates())
    }
}

/// 三角形（左）を、それが覆う空間ID（右）へ変換する。図はズームレベル 21 の例。
///
/// ![三角形と、それが覆う空間ID][triangle_cover]
#[doc = doc_image!("triangle_cover", "docs/images/triangle_cover.jpg")]
impl CoverSingleIds for Triangle {
    type Value<'a> = ();

    fn cover_single_ids_with<'a, V, F>(
        &'a self,
        z: impl Into<u8>,
        mut f: F,
    ) -> Result<impl Iterator<Item = (SingleId, V)> + 'a, Error>
    where
        V: Clone + 'a,
        F: FnMut(Self::Value<'a>) -> V + 'a,
    {
        let value = f(());
        let z = z.into();
        let points: [Vec3FractionalId; 3] = [
            Vec3FractionalId::from(self.points[0].fractional_id(z)?),
            Vec3FractionalId::from(self.points[1].fractional_id(z)?),
            Vec3FractionalId::from(self.points[2].fractional_id(z)?),
        ];
        let diff_f = libm::floor(points[0].a().max(points[1].a()).max(points[2].a()))
            - libm::floor(points[0].a().min(points[1].a()).min(points[2].a()));
        let diff_x = libm::floor(points[0].b().max(points[1].b()).max(points[2].b()))
            - libm::floor(points[0].b().min(points[1].b()).min(points[2].b()));
        let diff_y = libm::floor(points[0].c().max(points[1].c()).max(points[2].c()))
            - libm::floor(points[0].c().min(points[1].c()).min(points[2].c()));
        let max_diff = diff_f.max(diff_x).max(diff_y);

        // 3頂点が同じ空間IDに収まる場合や三角形が潰れている場合に、内部の判定の代わりに返す空間ID。
        let mut ids = Vec::new();
        let mut inner = None;
        if max_diff == 0.0 {
            // 3頂点が同じ空間IDに収まる場合、三角形はその空間IDだけを覆う。
            ids.push(self.points[0].single_id(z)?);
        } else {
            // 最長辺に対する高さ（空間ID単位）。2点が同一・至近の場合や3点が一直線上にある場合は 0 に近づく。
            let vec_a = points[1] - points[0];
            let vec_b = points[2] - points[0];
            let vec_c = points[2] - points[1];
            let longest = vec_a
                .norm_squared()
                .max(vec_b.norm_squared())
                .max(vec_c.norm_squared());
            let height = libm::sqrt(vec_a.cross(&vec_b).norm_squared() / longest);
            if height < 1.0 {
                // 高さが空間ID1つ分に満たない三角形では、内部の判定が辺上の空間IDを取りこぼす
                // （面積が 0 なら法線が定まらず、判定そのものが意味をなさない）。
                // このような三角形は3辺の近傍に収まるため、3辺が覆う空間IDを返す。
                for (i, j) in [(0, 1), (1, 2), (2, 0)] {
                    ids.extend(Line::new([self.points[i], self.points[j]]).cover_single_ids(z)?);
                }
            } else {
                let steps = libm::ceil(max_diff / 8.0) as u32;
                inner = Some(
                    self.divide(steps)?
                        .flat_map(move |tri| tri.single_ids_limited(z).ok().into_iter().flatten()),
                );
            }
        }

        let mut seen = HashSet::new();
        let voxels = ids
            .into_iter()
            .chain(inner.into_iter().flatten())
            .filter(move |voxel| seen.insert(*voxel));
        Ok(voxels.map(move |id| (id, value.clone())))
    }
}
