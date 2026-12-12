use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::{Coordinate, CoverSingleIds, Cylinder};

fn sorted_ids(cylinder: &Cylinder, z: u8) -> Vec<String> {
    let mut ids: Vec<String> = cylinder
        .cover_single_ids(z)
        .unwrap()
        .map(|id| id.to_string())
        .collect();
    ids.sort();
    ids
}

mod cover_single_ids {
    use super::*;

    /// 鉛直方向に伸びる円柱（半径5m、高さ32m）を変換する
    #[test]
    fn vertical_cylinder_at_z18() {
        let start = Coordinate::new(35.681, 139.766, 0.0).unwrap();
        let end = Coordinate::new(35.681, 139.766, 32.0).unwrap();
        let cylinder = Cylinder::new(start, end, 5.0).unwrap();
        insta::assert_debug_snapshot!(sorted_ids(&cylinder, 18));
    }

    /// 水平方向に伸びる円柱（半径5m）を変換する
    #[test]
    fn horizontal_cylinder_at_z18() {
        let start = Coordinate::new(35.681, 139.766, 10.0).unwrap();
        let end = Coordinate::new(35.682, 139.767, 10.0).unwrap();
        let cylinder = Cylinder::new(start, end, 5.0).unwrap();
        insta::assert_debug_snapshot!(sorted_ids(&cylinder, 18));
    }

    /// 斜め方向に伸びる円柱（半径5m）を変換する
    #[test]
    fn diagonal_cylinder_at_z18() {
        let start = Coordinate::new(35.681, 139.766, 0.0).unwrap();
        let end = Coordinate::new(35.682, 139.767, 32.0).unwrap();
        let cylinder = Cylinder::new(start, end, 5.0).unwrap();
        insta::assert_debug_snapshot!(sorted_ids(&cylinder, 18));
    }

    /// 高さが 0 またはほぼ 0 の円柱は円盤として扱われ、同じ向きの薄い円柱と同じ空間IDを返す
    #[test]
    fn flat_cylinder_matches_thin_cylinder() {
        use crate::{CoverRangeIds, ZoomLevel};
        use hashbrown::HashSet;

        let start = Coordinate::new(35.681236, 139.767125, 10.5).unwrap();
        let shift = |d_lon: f64, d_alt: f64| {
            Coordinate::new(35.681236, 139.767125 + d_lon, 10.5 + d_alt).unwrap()
        };
        // (円盤とみなされる終点, 比較対象の薄い円柱の終点)
        let cases = [
            // 始点と終点が一致する場合は水平な円盤になる
            (start, shift(0.0, 1e-3)),
            // 鉛直方向にごくわずかにずれた場合も水平な円盤になる
            (shift(0.0, 1e-9), shift(0.0, 1e-3)),
            // 東西方向にごくわずかにずれた場合は、鉛直な円盤になる
            (shift(5e-12, 0.0), shift(1e-9, 0.0)),
        ];
        for (flat_end, thin_end) in cases {
            let flat = Cylinder::new(start, flat_end, 5.0).unwrap();
            let thin = Cylinder::new(start, thin_end, 5.0).unwrap();
            assert!(flat.is_flat() && !thin.is_flat());
            for z in [18u8, 25] {
                let expected: HashSet<_> = thin.cover_single_ids(z).unwrap().collect();
                let single: HashSet<_> = flat.cover_single_ids(z).unwrap().collect();
                let range: HashSet<_> = flat
                    .cover_range_ids(z)
                    .unwrap()
                    .flat_map(|id| id.single_ids().collect::<Vec<_>>())
                    .collect();
                assert_eq!(single, expected, "z={z}, end={flat_end:?}");
                assert_eq!(range, expected, "z={z}, end={flat_end:?}");
                let surfaces = flat.rough_surfaces_with_z(ZoomLevel::new(z).unwrap());
                assert_eq!(surfaces.count(), 1, "z={z}, end={flat_end:?}");
            }
        }
    }

    /// cos, sinによる近似曲面の計算で、境界スレスレにある `SingleId` を拾うか拾わないかがOSの標準ライブラリ（libm等）の実装によって揺れるケース。
    #[ignore]
    #[test]
    fn os_rounding_boundary_cylinder_at_z18() {
        let start = Coordinate::new(35.681, 139.766, 0.0).unwrap();
        let end = Coordinate::new(35.681, 139.766, 12.0).unwrap();
        // 微細な半径を設定し、三角関数の結果がそのまま境界となるようにする
        let cylinder = Cylinder::new(start, end, 0.000_000_1).unwrap();
        insta::assert_debug_snapshot!(sorted_ids(&cylinder, 18));
    }
}
