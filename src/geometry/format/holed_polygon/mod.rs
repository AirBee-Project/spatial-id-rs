use alloc::vec::Vec;
use hashbrown::HashSet;

use crate::{CoverSingleIds, Epsilon, Error, GeometryError, Line, Polygon, SingleId};

mod projected_ring;

use projected_ring::ProjectedRing;

/// 外周と穴（内周）からなる面。
///
/// 穴は [`Polygon`] の内部状態にせず、この型が別に持つ。穴の内部は覆わず、穴の境界線は覆う。
#[derive(Debug, Clone)]
pub struct HoledPolygon {
    exterior: Polygon,
    holes: Vec<Polygon>,
}

impl HoledPolygon {
    /// 穴が外周の内側に収まっているかを `epsilon` の許容で検証して作成する。
    ///
    /// 収まっていない穴があれば [`GeometryError::HoleOutsideExterior`] を返す。`index` は `holes` での位置（0 始まり）。
    pub fn new_epsilon(
        exterior: Polygon,
        holes: Vec<Polygon>,
        epsilon: Epsilon,
    ) -> Result<Self, Error> {
        let mut projected = None;
        for (index, hole) in holes.iter().enumerate() {
            if hole.vertices().is_empty() {
                continue;
            }
            let projected =
                projected.get_or_insert_with(|| ProjectedRing::new(exterior.vertices()));
            if !projected.contains_ring(hole.vertices(), epsilon.as_meters()) {
                return Err(GeometryError::HoleOutsideExterior { index }.into());
            }
        }
        Ok(Self { exterior, holes })
    }

    /// 穴のない面。
    pub fn from_exterior(exterior: Polygon) -> Self {
        Self {
            exterior,
            holes: Vec::new(),
        }
    }

    pub fn exterior(&self) -> &Polygon {
        &self.exterior
    }

    pub fn holes(&self) -> &[Polygon] {
        &self.holes
    }

    /// 外周が覆う空間IDから、穴の内部の空間IDを除いたものを返す。
    pub fn cover_single_ids(&self, z: u8) -> Result<HashSet<SingleId>, Error> {
        let mut ids: HashSet<SingleId> = self.exterior.cover_single_ids(z)?.collect();
        for hole in &self.holes {
            let vertices = hole.vertices();
            let Some(&first) = vertices.first() else {
                continue;
            };
            let mut closed = vertices.clone();
            closed.push(first);
            let boundary: HashSet<SingleId> = Line::cover_polyline(&closed, z)?.collect();
            for id in hole.cover_single_ids(z)? {
                if !boundary.contains(&id) {
                    ids.remove(&id);
                }
            }
        }
        Ok(ids)
    }
}
