#[cfg(feature = "unstable")]
use alloc::vec;
use alloc::vec::Vec;
#[cfg(feature = "unstable")]
use core::f64::consts::PI;

#[cfg(feature = "unstable")]
use i_overlay::core::fill_rule::FillRule;
#[cfg(feature = "unstable")]
use i_overlay::core::overlay::ContourDirection;
#[cfg(feature = "unstable")]
use i_overlay::core::overlay_rule::OverlayRule;
#[cfg(feature = "unstable")]
use i_overlay::float::overlay::{FloatOverlay, OverlayOptions};
#[cfg(feature = "unstable")]
use i_overlay::mesh::float::outline::offset::OutlineOffset;
#[cfg(feature = "unstable")]
use i_overlay::mesh::float::style::{LineJoin, OutlineStyle};

use crate::geometry::Epsilon;
use crate::geometry::plane::PlaneFrame;
use crate::{Coordinate, Error, GeometryError, Point, Vec2};

pub mod geometry_relation;
pub mod impls;

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, PartialEq)]
/// 3 次元空間における多角形（ポリゴン）を表す型。
///
/// 頂点リスト（[Coordinate] の Vec）で定義される平面的な領域を表す。
/// 生成時に重複頂点を除き、自己交差と面積を検証するため、常に有効な形状のみが構築される。
///
/// ![多角形][polygon]
#[doc = doc_image!("polygon", "docs/images/polygon.jpg")]
pub struct Polygon {
    vertices: Vec<Coordinate>,
    #[cfg(feature = "unstable")]
    holes: Vec<Vec<Coordinate>>,
}

impl Polygon {
    /// 頂点座標のイテレータからデフォルト許容誤差（[`Epsilon::DEFAULT`]）を使って新しい [Polygon] を作成する。
    ///
    /// # エラー
    /// - 正規化後の頂点数が 3 未満の場合は [`GeometryError::PolygonTooFewVertices`] を返す。
    /// - 面積が 0（共線など）の場合は [`GeometryError::PolygonZeroArea`] を返す。
    /// - リングが自己交差している場合は [`GeometryError::PolygonSelfIntersecting`] を返す。
    pub fn new(raw_points: impl IntoIterator<Item = Coordinate>) -> Result<Self, Error> {
        Self::new_epsilon(raw_points, Epsilon::DEFAULT)
    }

    /// 頂点座標のイテレータと指定した許容誤差から新しい [Polygon] を作成する。
    pub fn new_epsilon(
        raw_points: impl IntoIterator<Item = Coordinate>,
        epsilon: Epsilon,
    ) -> Result<Self, Error> {
        let eps = epsilon.as_meters();
        let iter = raw_points.into_iter();
        let mut vertices: Vec<Coordinate> = Vec::with_capacity(iter.size_hint().0);
        for point in iter {
            if vertices
                .last()
                .is_some_and(|last| last.eq_epsilon(&point, epsilon))
            {
                continue;
            }
            vertices.push(point);
        }

        if vertices.len() > 1 && vertices[0].eq_epsilon(vertices.last().unwrap(), epsilon) {
            vertices.pop();
        }

        if vertices.len() < 3 {
            return Err(GeometryError::PolygonTooFewVertices {
                count: vertices.len(),
            }
            .into());
        }

        let (_, pts_2d) = PlaneFrame::with_projected(&vertices, eps)?;
        Vec2::validate_ring(&pts_2d, eps)?;

        Ok(Self {
            vertices,
            #[cfg(feature = "unstable")]
            holes: Vec::new(),
        })
    }

    /// 2 つの [Polygon] が同一平面上にあるかを、デフォルト許容誤差（[`Epsilon::DEFAULT`]）で判定する。
    ///
    /// `other` のいずれの頂点も、`self` が張る平面からの距離が許容誤差以内なら `true` を返す。
    ///
    /// # Examples
    /// ```
    /// # use spatial_id::geometry::{Coordinate, Polygon};
    /// let c = |lat, lon, alt| Coordinate::new(lat, lon, alt).unwrap();
    /// let a = Polygon::new([c(35.0, 139.0, 0.0), c(35.0, 139.01, 0.0), c(35.01, 139.0, 0.0)]).unwrap();
    /// let b = Polygon::new([c(35.0, 139.0, 0.0), c(35.01, 139.01, 0.0), c(35.01, 139.0, 0.0)]).unwrap();
    /// let tilted = Polygon::new([c(35.0, 139.0, 0.0), c(35.0, 139.01, 100.0), c(35.01, 139.0, 0.0)]).unwrap();
    ///
    /// assert!(a.is_coplanar(&b));
    /// assert!(!a.is_coplanar(&tilted));
    /// ```
    pub fn is_coplanar(&self, other: &Polygon) -> bool {
        self.is_coplanar_epsilon(other, Epsilon::DEFAULT)
    }

    /// 2 つの [Polygon] が同一平面上にあるかを、指定した許容誤差で判定する。
    ///
    /// `other` のいずれの頂点も、`self` が張る平面からの距離（メートル）が許容誤差以内なら `true` を返す。
    /// 距離は頂点ごとに平面の法線方向で測り、合計ではなく最も離れた頂点で判定する。
    pub fn is_coplanar_epsilon(&self, other: &Polygon, epsilon: Epsilon) -> bool {
        let Ok((frame, _)) = PlaneFrame::with_projected(&self.vertices, 0.0) else {
            return false;
        };
        other
            .vertices
            .iter()
            .all(|&c| frame.distance(c) <= epsilon.as_meters())
    }

    /// 複数の同一平面上の [Polygon] を、デフォルト許容誤差（[`Epsilon::DEFAULT`]）で統合し、
    /// 統合結果の内部に発生した穴は埋めて返す。
    ///
    /// # エラー
    /// - 基準となる先頭要素と同一平面上にない要素がある場合は [`GeometryError::PolygonNotCoplanar`] を返す。
    /// - 統合結果を [Polygon] にできない場合は、[`Polygon::new_epsilon`] と同じエラー
    ///   （[`GeometryError::PolygonSelfIntersecting`] など）を返す。
    /// - 統合結果の頂点を [Coordinate] に変換できない場合は、その変換のエラーを返す。
    #[cfg(feature = "unstable")]
    pub fn merge_filling_holes(polygons: &[Polygon]) -> Result<Vec<Polygon>, Error> {
        Self::merge_filling_holes_epsilon(polygons, Epsilon::DEFAULT)
    }

    /// 複数の同一平面上の [Polygon] を、指定した許容誤差で統合し、
    /// 統合結果の内部に発生した穴は埋めて返す。
    ///
    /// 許容誤差より狭い隙間で離れた要素も統合する。
    ///
    /// # エラー
    /// - 基準となる先頭要素と同一平面上にない要素がある場合は [`GeometryError::PolygonNotCoplanar`] を返す。
    /// - 統合結果を [Polygon] にできない場合は、[`Polygon::new_epsilon`] と同じエラー
    ///   （[`GeometryError::PolygonSelfIntersecting`] など）を返す。
    /// - 統合結果の頂点を [Coordinate] に変換できない場合は、その変換のエラーを返す。
    #[cfg(feature = "unstable")]
    pub fn merge_filling_holes_epsilon(
        polygons: &[Polygon],
        epsilon: Epsilon,
    ) -> Result<Vec<Polygon>, Error> {
        let [base, rest @ ..] = polygons else {
            return Ok(Vec::new());
        };
        if rest.is_empty() {
            return Ok(vec![base.clone()]);
        }
        for (idx, poly) in polygons.iter().enumerate().skip(1) {
            if !base.is_coplanar_epsilon(poly, epsilon) {
                return Err(GeometryError::PolygonNotCoplanar { index: idx }.into());
            }
        }

        let eps = epsilon.as_meters();
        let (frame, base_ring) = PlaneFrame::with_projected(&base.vertices, eps)?;
        let rings = core::iter::once(base_ring).chain(
            rest.iter()
                .map(|poly| poly.vertices.iter().map(|&c| frame.project(c)).collect()),
        );

        Self::union_filling_holes(rings, eps)
            .into_iter()
            .map(|ring| {
                let coords = ring
                    .into_iter()
                    .map(|pt| frame.unproject(pt))
                    .collect::<Result<Vec<_>, _>>()?;
                Polygon::new_epsilon(coords, epsilon)
            })
            .collect()
    }

    /// 指定した複数の穴（内周リング）をあけた新しい [Polygon] を、デフォルト許容誤差（[`Epsilon::DEFAULT`]）で作成する。
    ///
    /// 重なりや辺の接触がある穴同士は統合され、穴の中に発生する島も埋められる。
    /// 既存の穴がある場合はそれらも合わせて統合される。
    ///
    /// # エラー
    /// - `self` と同一平面上にない穴がある場合は [`GeometryError::PolygonNotCoplanar`] を返す。
    /// - 穴が外周の境界に接触している、または外周からはみ出している場合（外周を完全に包む場合を含む）は
    ///   [`GeometryError::HoleOutsideExterior`] を返す。
    /// - 統合した穴がリングとして不正な場合は、[`Polygon::new_epsilon`] と同じエラー
    ///   （[`GeometryError::PolygonSelfIntersecting`] など）を返す。
    /// - 統合した穴の頂点を [Coordinate] に変換できない場合は、その変換のエラーを返す。
    ///
    /// どちらの `index` も引数 `holes` での位置（0 始まり）を表す。
    #[cfg(feature = "unstable")]
    pub fn with_holes(&self, holes: &[Polygon]) -> Result<Self, Error> {
        self.with_holes_epsilon(holes, Epsilon::DEFAULT)
    }

    /// 指定した複数の穴（内周リング）をあけた新しい [Polygon] を、指定した許容誤差で作成する。
    ///
    /// 許容誤差より狭い隙間で離れた穴も統合する。
    ///
    /// # エラー
    /// [`Polygon::with_holes`] と同じ。
    #[cfg(feature = "unstable")]
    pub fn with_holes_epsilon(&self, holes: &[Polygon], epsilon: Epsilon) -> Result<Self, Error> {
        if holes.is_empty() {
            return Ok(self.clone());
        }

        let eps = epsilon.as_meters();
        let (frame, outer) = PlaneFrame::with_projected(&self.vertices, eps)?;
        let project =
            |ring: &[Coordinate]| -> Vec<Vec2> { ring.iter().map(|&c| frame.project(c)).collect() };

        let mut rings = Vec::with_capacity(holes.len() + self.holes.len());
        for (index, hole) in holes.iter().enumerate() {
            if !hole.vertices.iter().all(|&c| frame.distance(c) <= eps) {
                return Err(GeometryError::PolygonNotCoplanar { index }.into());
            }
            let ring = project(&hole.vertices);
            if !Vec2::ring_is_strictly_inside(&ring, &outer, eps) {
                return Err(GeometryError::HoleOutsideExterior { index }.into());
            }
            rings.push(ring);
        }
        // 既存の穴は作成時に検証済みなので、検証せずに統合へ加える。
        rings.extend(self.holes.iter().map(|hole| project(hole)));

        // 新しい穴は外周から eps より離れていて、統合で広がるのは eps / 2 以内なので、
        // 統合後の穴は外周の内側に収まる。既存の穴が今より小さい eps で作られていた場合は、この限りではない。
        let holes = Self::union_filling_holes(rings.into_iter(), eps)
            .into_iter()
            .map(|ring| {
                Vec2::validate_ring(&ring, eps)?;
                ring.into_iter().map(|pt| frame.unproject(pt)).collect()
            })
            .collect::<Result<_, Error>>()?;

        Ok(Self {
            vertices: self.vertices.clone(),
            holes,
        })
    }

    /// [Polygon]を構成する点を返す。
    pub fn vertices(&self) -> &Vec<Coordinate> {
        &self.vertices
    }

    /// [Polygon] の穴（内周リング）のリストを返す。
    #[cfg(feature = "unstable")]
    pub fn holes(&self) -> &[Vec<Coordinate>] {
        &self.holes
    }

    /// 平面上のリング群の和をとり、穴を埋めた外周だけを返す。
    ///
    /// 和をとる前に `eps / 2` だけ膨らませ、とったあとに同じだけ縮める（closing）。
    /// i_overlay は許容誤差で頂点を寄せないため、座標変換の丸め誤差でできた隙間や
    /// `eps` より狭い隙間をこれで閉じる。
    #[cfg(feature = "unstable")]
    fn union_filling_holes(rings: impl Iterator<Item = Vec<Vec2>>, eps: f64) -> Vec<Vec<Vec2>> {
        // 鋭い頂点を面取りせずに膨張・収縮で元の形へ戻すため、Miter の下限角を最小にする。
        let style = |offset: f64| OutlineStyle::new(offset).line_join(LineJoin::Miter(0.01 * PI));
        let outers = |shapes: Vec<Vec<Vec<[f64; 2]>>>| {
            shapes
                .into_iter()
                .filter_map(|shape| shape.into_iter().next())
                .collect::<Vec<_>>()
        };

        let contours: Vec<Vec<[f64; 2]>> = rings
            .map(|mut pts| {
                Vec2::ensure_ccw(&mut pts);
                pts.into_iter().map(|p| [p.x, p.y]).collect()
            })
            .collect();

        let mut options = OverlayOptions::<f64, i64>::default();
        options.output_direction = ContourDirection::CounterClockwise;
        options.ogc = true;
        // 膨張後の穴は捨てるので、島だった外周は収縮時の和で大きな外周に吸収される。
        let dilated = outers(contours.outline_custom_as::<i64>(&style(0.5 * eps), options));
        if eps > 0.0 {
            options.min_output_area = 0.5 * eps * eps;
        }
        let eroded = outers(dilated.outline_custom_as::<i64>(&style(-0.5 * eps), options));
        // 収縮の出力では 1 点で接する図形が 1 本の輪郭のまま残るため、OGC の和で分ける。
        let closed = outers(
            FloatOverlay::<[f64; 2], i64>::from_subj_custom(&eroded, options, Default::default())
                .overlay(OverlayRule::Subject, FillRule::Positive),
        );

        let dedup_eps2 = eps * eps;
        let collinear_eps = if eps > 0.0 { eps.min(1e-6) } else { 1e-12 };
        let collinear_eps2 = collinear_eps * collinear_eps;
        closed
            .into_iter()
            .filter_map(|outer| {
                let mut pts: Vec<Vec2> = outer.into_iter().map(|[x, y]| Vec2::new(x, y)).collect();
                Vec2::simplify_ring(&mut pts, dedup_eps2, collinear_eps2);
                (pts.len() >= 3).then_some(pts)
            })
            .collect()
    }
}
