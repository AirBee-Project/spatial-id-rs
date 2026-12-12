use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::{Coordinate, CoverSingleIds, Triangle};

fn sorted_ids(tri: &Triangle, z: u8) -> Vec<String> {
    let mut ids: Vec<String> = tri
        .cover_single_ids(z)
        .unwrap()
        .map(|id| id.to_string())
        .collect();
    ids.sort();
    ids
}

mod cover_single_ids {
    use super::*;

    /// 同一高度上に並ぶ水平な三角形を変換する
    #[test]
    fn horizontal_triangle_at_z25() {
        let p0 = Coordinate::new(35.681, 139.766, 10.0).unwrap();
        let p1 = Coordinate::new(35.682, 139.766, 10.0).unwrap();
        let p2 = Coordinate::new(35.681, 139.767, 10.0).unwrap();
        let tri = Triangle::new([p0, p1, p2]);
        insta::assert_debug_snapshot!(sorted_ids(&tri, 25));
    }

    /// 高度方向に傾いた三角形を変換する
    #[test]
    fn tilted_triangle_at_z25() {
        let p0 = Coordinate::new(35.681, 139.766, 0.0).unwrap();
        let p1 = Coordinate::new(35.682, 139.766, 0.0).unwrap();
        let p2 = Coordinate::new(35.681, 139.766, 64.0).unwrap();
        let tri = Triangle::new([p0, p1, p2]);
        insta::assert_debug_snapshot!(sorted_ids(&tri, 25));
    }

    /// 緯度・経度・高度がすべて異なる立体的な三角形を変換する
    #[test]
    fn three_dimensional_triangle_at_z25() {
        let p0 = Coordinate::new(35.681, 139.766, 0.0).unwrap();
        let p1 = Coordinate::new(35.683, 139.767, 0.0).unwrap();
        let p2 = Coordinate::new(35.682, 139.766, 64.0).unwrap();
        let tri = Triangle::new([p0, p1, p2]);
        insta::assert_debug_snapshot!(sorted_ids(&tri, 25));
    }

    /// 3頂点が同じ空間IDに収まる三角形（同一点・至近の点・小さな三角形）は、その空間IDを1つだけ返す
    #[test]
    fn vertices_in_same_voxel_return_single_id() {
        use crate::Point;

        let p0 = Coordinate::new(35.681236, 139.767125, 10.5).unwrap();
        let p1 = Coordinate::new(35.681_236_000_1, 139.767_125_000_1, 10.500_000_1).unwrap();
        let p2 = Coordinate::new(35.681_236_2, 139.767_125_2, 10.5).unwrap();
        for z in [0u8, 10, 20, 25] {
            let expected = [p0.single_id(z).unwrap()];
            for points in [[p0, p0, p0], [p0, p1, p1], [p0, p1, p2]] {
                let ids: Vec<_> = Triangle::new(points).cover_single_ids(z).unwrap().collect();
                assert_eq!(ids, expected, "z={z}, points={points:?}");
            }
        }
    }

    /// 2点が同一・至近の場合や3点が一直線上にある場合は、頂点の順序によらず3辺が覆う空間IDを返す
    #[test]
    fn degenerate_triangle_matches_edges() {
        use crate::Line;
        use hashbrown::HashSet;

        let a = Coordinate::new(35.681236, 139.767125, 10.5).unwrap();
        let near_a = Coordinate::new(35.681_236_000_1, 139.767_125_000_1, 10.500_000_1).unwrap();
        let mid = Coordinate::new(35.681_368, 139.767_312_5, 10.5).unwrap();
        let far = Coordinate::new(35.6815, 139.7675, 10.5).unwrap();
        let z = 25u8;
        for [p0, p1, p2] in [[a, a, far], [a, near_a, far], [a, mid, far]] {
            let mut expected = HashSet::new();
            for (s, e) in [(p0, p1), (p1, p2), (p2, p0)] {
                expected.extend(Line::new([s, e]).cover_single_ids(z).unwrap());
            }
            assert!(expected.len() > 1);
            for points in [[p0, p1, p2], [p1, p2, p0], [p2, p0, p1], [p0, p2, p1]] {
                let ids: Vec<_> = Triangle::new(points).cover_single_ids(z).unwrap().collect();
                let set: HashSet<_> = ids.iter().copied().collect();
                assert_eq!(ids.len(), set.len(), "重複がある: points={points:?}");
                assert_eq!(set, expected, "points={points:?}");
            }
        }
    }

    /// Triangle を構成する頂点が、ちょうど空間IDの境界付近にあるため、外積・sqrt・floor等の計算過程のわずかな誤差で、隣接する `SingleId` を拾うか拾わないか（OS依存性）が変わるケース。
    #[ignore]
    #[test]
    fn os_rounding_boundary_triangle_at_z25() {
        let p0 = Coordinate::new(35.681, 139.766, 1.0 - f64::EPSILON * 5.0).unwrap();
        let p1 = Coordinate::new(35.681 + f64::EPSILON * 100.0, 139.766, 1.0).unwrap();
        let p2 = Coordinate::new(35.681, 139.766 + f64::EPSILON * 100.0, 1.0).unwrap();
        let tri = Triangle::new([p0, p1, p2]);
        insta::assert_debug_snapshot!(sorted_ids(&tri, 25));
    }
}
