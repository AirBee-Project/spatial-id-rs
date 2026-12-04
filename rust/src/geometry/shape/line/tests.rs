use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::{Coordinate, CoverSingleIds, Line};

fn sorted_ids(line: &Line, z: u8) -> Vec<String> {
    let mut ids: Vec<String> = line
        .cover_single_ids(z)
        .unwrap()
        .map(|id| id.to_string())
        .collect();
    ids.sort();
    ids
}

mod cover_single_ids {
    use super::*;

    /// 緯度・経度方向に伸びる水平な線分を変換する
    #[test]
    fn flat_segment_at_z25() {
        let p0 = Coordinate::new(35.681, 139.766, 0.0).unwrap();
        let p1 = Coordinate::new(35.682, 139.767, 0.0).unwrap();
        let line = Line::new([p0, p1]);
        insta::assert_debug_snapshot!(sorted_ids(&line, 25));
    }

    /// 高度方向に伸びる垂直な線分を変換する
    #[test]
    fn vertical_segment_at_z25() {
        let p0 = Coordinate::new(35.681, 139.766, 0.0).unwrap();
        let p1 = Coordinate::new(35.681, 139.766, 100.0).unwrap();
        let line = Line::new([p0, p1]);
        insta::assert_debug_snapshot!(sorted_ids(&line, 25));
    }

    /// 緯度・経度・高度がすべて異なる斜め線分を変換する
    #[test]
    fn diagonal_segment_at_z25() {
        let p0 = Coordinate::new(35.680, 139.765, 0.0).unwrap();
        let p1 = Coordinate::new(35.683, 139.768, 60.0).unwrap();
        let line = Line::new([p0, p1]);
        insta::assert_debug_snapshot!(sorted_ids(&line, 25));
    }

    #[test]
    fn cover_polyline_matches_individual_lines() {
        let p0 = Coordinate::new(35.680, 139.765, 0.0).unwrap();
        let p1 = Coordinate::new(35.682, 139.766, 0.0).unwrap();
        let p2 = Coordinate::new(35.683, 139.768, 0.0).unwrap();
        let polyline_ids: hashbrown::HashSet<_> =
            Line::cover_polyline(&[p0, p1, p2], 20u8).unwrap().collect();

        let mut expected = hashbrown::HashSet::new();
        expected.extend(Line::new([p0, p1]).cover_single_ids(20u8).unwrap());
        expected.extend(Line::new([p1, p2]).cover_single_ids(20u8).unwrap());

        assert_eq!(polyline_ids, expected);
    }

    /// 両端が同一の点である線分は、その点の空間IDを1つだけ返す
    #[test]
    fn same_endpoints_return_single_id() {
        use crate::Point;

        let p = Coordinate::new(35.681236, 139.767125, 10.5).unwrap();
        let line = Line::new([p, p]);
        for z in [0u8, 10, 20, 25] {
            let ids: Vec<_> = line.cover_single_ids(z).unwrap().collect();
            assert_eq!(ids, [p.single_id(z).unwrap()], "z={z}");
        }
    }

    /// 同じ空間ID内に収まるほど近い2点を端点とする線分は、その空間IDを1つだけ返す
    #[test]
    fn nearby_endpoints_in_same_voxel_return_single_id() {
        use crate::Point;

        let p0 = Coordinate::new(35.681236, 139.767125, 10.5).unwrap();
        let p1 = Coordinate::new(35.681_236_000_1, 139.767_125_000_1, 10.500_000_1).unwrap();
        let line = Line::new([p0, p1]);
        for z in [0u8, 10, 20, 25] {
            // 前提: 2点が同じ空間IDに属している
            assert_eq!(p0.single_id(z).unwrap(), p1.single_id(z).unwrap(), "z={z}");
            let ids: Vec<_> = line.cover_single_ids(z).unwrap().collect();
            assert_eq!(ids, [p0.single_id(z).unwrap()], "z={z}");
        }
    }

    /// DDAアルゴリズム内部の sqrt() や複数の floor() を経由するため、浮動小数点誤差によって引かれる軌跡ブロック（空間ID群）が変わる可能性が高いケース。
    #[ignore]
    #[test]
    fn os_rounding_boundary_line_at_z25() {
        let p0 = Coordinate::new(35.681, 139.766, 0.0).unwrap();
        // Z=25 などのスケールでちょうど境界付近を通るような微小な斜め線を設定
        let p1 = Coordinate::new(
            35.681 + f64::EPSILON * 100.0,
            139.766 - f64::EPSILON * 100.0,
            0.000_000_1,
        )
        .unwrap();
        let line = Line::new([p0, p1]);
        insta::assert_debug_snapshot!(sorted_ids(&line, 25));
    }
}
