//! CityGML の形状を、図形の型へ変換する途中の表現。

use alloc::vec::Vec;
use hashbrown::HashSet;

use crate::geometry::format::HoledPolygon;
use crate::{Error, SingleId};

/// 読み取る LOD。LOD0 は足跡や屋根の輪郭で立体にならないため扱わない。
#[derive(Debug, Clone, Copy)]
pub(super) struct Lod(usize);

impl Lod {
    const COUNT: usize = 3;

    /// `lod1Solid` や `lod2MultiSurface` のような要素名が示す LOD。
    pub(super) fn from_element(local_name: &[u8]) -> Option<Self> {
        let [b'l', b'o', b'd', digit @ b'1'..=b'3', rest @ ..] = local_name else {
            return None;
        };
        (rest == b"Solid" || rest == b"MultiSurface").then(|| Self((digit - b'1') as usize))
    }
}

/// 地物 1 件の、LOD ごとの面。
#[derive(Debug, Clone, Default)]
pub(super) struct LodSurfaces([Vec<HoledPolygon>; Lod::COUNT]);

impl LodSurfaces {
    pub(super) fn push(&mut self, lod: Lod, polygon: HoledPolygon) {
        self.0[lod.0].push(polygon);
    }

    pub(super) fn clear(&mut self) {
        self.0.iter_mut().for_each(Vec::clear);
    }

    /// 面を持つ LOD の面を、LOD の高い順に返す。
    pub(super) fn highest_first(self) -> impl Iterator<Item = Vec<HoledPolygon>> {
        self.0
            .into_iter()
            .rev()
            .filter(|polygons| !polygons.is_empty())
    }
}

/// 面の集まり。面だけを覆い、内部は覆わない。
#[derive(Clone, Copy)]
pub(super) struct Surfaces<'a>(pub(super) &'a [HoledPolygon]);

impl Surfaces<'_> {
    /// 隣り合う面は境界の ID を共有するので、重複を除く。
    pub(super) fn cover(self, z: u8) -> Result<HashSet<SingleId>, Error> {
        let mut ids = HashSet::new();
        for polygon in self.0 {
            ids.extend(polygon.cover_single_ids(z)?);
        }
        Ok(ids)
    }
}
