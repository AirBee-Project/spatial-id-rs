use alloc::{string::String, vec::Vec};

use super::Dem;
use crate::{
    Coordinate, CoverRangeIds, CoverSingleIds, Error, GeometryError, Point, SingleId,
    SpatialIdError,
};

const X: [[u32; 2]; 3] = [[3716619, 3716621], [3716621, 3716624], [3716624, 3716626]];
const Y: [[u32; 2]; 2] = [[1661351, 1661353], [1661353, 1661354]];

/// ズームレベル 22において、どの DEM 構成点も異なる F になる標高。
const ALTITUDES: [Option<f64>; 6] = [
    Some(10.5),
    Some(20.5),
    Some(30.5),
    Some(40.5),
    Some(50.5),
    Some(-4.07),
];

/// 北緯 35.0〜35.0002 度、東経 139.0〜139.0006 度を `width` × `height` に分けた DEM。
fn dem(width: usize, height: usize, altitudes: &[Option<f64>]) -> Dem {
    let altitudes = altitudes.iter().copied();

    Dem::new(35.0, 139.0, 35.0002, 139.0006, width, height, altitudes).unwrap()
}

/// F, X, Y の範囲。
type Ranges = Vec<([i32; 2], [u32; 2], [u32; 2])>;

fn sorted_ranges(dem: &Dem, z: u8) -> Ranges {
    let mut ranges: Ranges = dem
        .cover_range_ids(z)
        .unwrap()
        .map(|id| {
            assert_eq!(id.z(), z);
            (id.f(), id.x(), id.y())
        })
        .collect();

    ranges.sort();

    ranges
}

mod new {
    use super::*;

    #[test]
    fn rejects_count_that_does_not_fill_grid() {
        for (width, height, count) in [(3, 2, 5), (3, 2, 7), (3, 2, 0), (usize::MAX, 2, 6)] {
            let altitudes = [Some(1.0); 7].into_iter().take(count);

            assert_eq!(
                Dem::new(35.0, 139.0, 35.0002, 139.0006, width, height, altitudes),
                Err(GeometryError::DemSizeMismatch {
                    width,
                    height,
                    count
                }
                .into())
            );
        }
    }

    #[test]
    fn rejects_corners_outside_spatial_id() {
        assert_eq!(
            Dem::new(35.0, 139.0, 89.0, 139.0006, 3, 2, ALTITUDES),
            Err(GeometryError::LatitudeOutOfRange { latitude: 89.0 }.into())
        );

        for (west, east) in [(139.0, 181.0), (f64::NAN, 139.0006), (139.0, f64::INFINITY)] {
            assert!(matches!(
                Dem::new(35.0, west, 35.0002, east, 3, 2, ALTITUDES),
                Err(Error::Geometry(GeometryError::LongitudeOutOfRange { .. }))
            ));
        }
    }

    #[test]
    fn accepts_corners_in_either_order() {
        let expected = dem(3, 2, &ALTITUDES);

        for (lat, lon) in [
            ([35.0002, 35.0], [139.0006, 139.0]),
            ([35.0, 35.0002], [139.0006, 139.0]),
            ([35.0002, 35.0], [139.0, 139.0006]),
        ] {
            let dem = Dem::new(lat[0], lon[0], lat[1], lon[1], 3, 2, ALTITUDES);
            assert_eq!(dem.as_ref(), Ok(&expected));
        }
    }

    #[test]
    fn accepts_empty_grid() {
        let dem = Dem::new(35.0, 139.0, 35.0002, 139.0006, 0, 0, []).unwrap();
        assert_eq!(dem.cover_range_ids(22).unwrap().count(), 0);
    }
}

mod cover_range_ids {
    use super::*;

    #[test]
    fn north_west_first_then_east_then_south_at_z22() {
        assert_eq!(
            sorted_ranges(&dem(3, 2, &ALTITUDES), 22),
            [
                ([-1, -1], X[2], Y[1]),
                ([1, 1], X[0], Y[0]),
                ([2, 2], X[1], Y[0]),
                ([3, 3], X[2], Y[0]),
                ([5, 5], X[0], Y[1]),
                ([6, 6], X[1], Y[1]),
            ]
        );
    }

    #[test]
    fn points_without_altitude_at_z22() {
        let dem = dem(3, 2, &[None, None, Some(30.5), None, None, Some(50.5)]);

        assert_eq!(
            sorted_ranges(&dem, 22),
            [([3, 3], X[2], Y[0]), ([6, 6], X[2], Y[1])]
        );
    }

    #[test]
    fn negative_altitude_at_z25() {
        let ranges = sorted_ranges(&dem(3, 2, &ALTITUDES), 25);

        assert_eq!(
            ranges[0],
            ([-5, -5], [29732992, 29733010], [13290826, 13290837])
        );

        let layers: Vec<_> = ranges.iter().map(|(f, ..)| f[0]).collect();

        assert_eq!(layers, [-5, 10, 20, 30, 40, 50]);
    }

    #[test]
    fn grid_size_at_z22() {
        let (all_x, all_y) = ([X[0][0], X[2][1]], [Y[0][0], Y[1][1]]);

        assert_eq!(
            sorted_ranges(&dem(1, 1, &[Some(10.5)]), 22),
            [([1, 1], all_x, all_y)]
        );

        assert_eq!(
            sorted_ranges(&dem(1, 2, &[Some(10.5), Some(20.5)]), 22),
            [([1, 1], all_x, Y[0]), ([2, 2], all_x, Y[1])]
        );
    }

    #[test]
    fn whole_grid_in_one_id_at_z0() {
        assert_eq!(
            sorted_ranges(&dem(3, 2, &ALTITUDES), 0),
            [
                ([-1, -1], [0, 0], [0, 0]),
                ([0, 0], [0, 0], [0, 0]),
                ([0, 0], [0, 0], [0, 0]),
            ]
        );
    }

    #[test]
    fn merges_neighbors_with_same_f_in_row_at_z22() {
        let altitudes = [
            Some(10.5),
            Some(15.9),
            Some(30.5),
            Some(40.5),
            None,
            Some(47.9),
        ];

        assert_eq!(
            sorted_ranges(&dem(3, 2, &altitudes), 22),
            [
                ([1, 1], [X[0][0], X[1][1]], Y[0]),
                ([3, 3], X[2], Y[0]),
                ([5, 5], X[0], Y[1]),
                ([5, 5], X[2], Y[1]),
            ]
        );
    }

    #[test]
    fn does_not_merge_across_rows_at_z22() {
        assert_eq!(
            sorted_ranges(&dem(1, 2, &[Some(10.5), Some(10.5)]), 22),
            [
                ([1, 1], [X[0][0], X[2][1]], Y[0]),
                ([1, 1], [X[0][0], X[2][1]], Y[1]),
            ]
        );
    }

    #[test]
    fn f_matches_coordinate() {
        let altitudes = [
            0.0,
            -0.0,
            0.999,
            1.0,
            -0.001,
            -1.0,
            7.999,
            8.0,
            -4.07,
            3776.24,
            33_554_431.999,
            33_554_432.0,
            -33_554_432.0,
        ];

        for z in [0, 1, 16, 22, 24, 25, 26, 30] {
            for altitude in altitudes {
                let ranges = sorted_ranges(&dem(1, 1, &[Some(altitude)]), z);
                let id = Coordinate::new(35.0, 139.0, altitude)
                    .unwrap()
                    .single_id(z)
                    .unwrap();

                assert_eq!(ranges[0].0, [id.f(); 2], "z={z}, altitude={altitude}");
            }
        }
    }

    #[test]
    fn zoom_level_out_of_range() {
        let without_altitude = dem(3, 2, &[None; 6]);
        let empty = Dem::new(35.0, 139.0, 35.0002, 139.0006, 0, 0, []).unwrap();

        for dem in [dem(3, 2, &ALTITUDES), without_altitude, empty] {
            assert_eq!(
                dem.cover_range_ids(31).err(),
                Some(SpatialIdError::ZOutOfRange { z: 31 }.into())
            );
        }
    }

    #[test]
    fn altitude_outside_spatial_id() {
        for altitude in [f64::NAN, f64::INFINITY, 1e300] {
            let result = dem(1, 1, &[Some(altitude)])
                .cover_range_ids(22)
                .map(Iterator::count);
            assert!(matches!(
                result,
                Err(Error::Geometry(GeometryError::AltitudeOutOfRange { .. }))
            ));
        }
    }

    #[test]
    fn edge_on_id_boundary_includes_next_id_at_z22() {
        let dem = Dem::new(35.0, 134.9994, 35.0002, 135.0, 3, 2, ALTITUDES).unwrap();
        let east_end = sorted_ranges(&dem, 22).into_iter().map(|(_, x, _)| x).max();

        assert_eq!(east_end, Some([3670013, 3670016]));
    }

    #[test]
    fn adjacent_grids_share_edge_at_z22() {
        let west = dem(3, 2, &ALTITUDES);
        let east = Dem::new(35.0, 139.0006, 35.0002, 139.0012, 3, 2, ALTITUDES).unwrap();
        let west_end = sorted_ranges(&west, 22).into_iter().map(|(_, x, _)| x[1]);
        let east_start = sorted_ranges(&east, 22).into_iter().map(|(_, x, _)| x[0]);

        assert_eq!(west_end.max(), Some(X[2][1]));
        assert_eq!(east_start.min(), Some(X[2][1]));
    }
}

mod cover_single_ids {
    use super::*;

    #[test]
    fn expands_every_range_at_z22() {
        let dem = dem(3, 2, &ALTITUDES);
        let mut ids: Vec<String> = dem
            .cover_single_ids(22)
            .unwrap()
            .map(|id| id.to_string())
            .collect();

        ids.sort();

        assert_eq!(ids.len(), (3 + 4 + 3) * 3 + (3 + 4 + 3) * 2);

        let mut expected: Vec<String> = dem
            .cover_range_ids(22)
            .unwrap()
            .flat_map(|id| id.single_ids())
            .map(|id| id.to_string())
            .collect();

        expected.sort();

        assert_eq!(ids, expected);
    }

    #[test]
    fn evaluates_value_once_at_z22() {
        let dem = dem(3, 2, &ALTITUDES);
        let mut calls = 0;
        let values: Vec<_> = dem
            .cover_single_ids_with(22, |()| {
                calls += 1;
                "terrain"
            })
            .unwrap()
            .map(|(_, value)| value)
            .collect();

        assert_eq!(values, ["terrain"; 50]);
        assert_eq!(calls, 1);
    }
}

mod cover_map {
    use super::*;

    fn volume(ids: impl Iterator<Item = SingleId>, z: u8) -> u64 {
        ids.map(|id| 1 << (3 * u32::from(z - id.z()))).sum()
    }

    #[test]
    fn attaches_value_to_every_id_at_z22() {
        let map = dem(3, 2, &ALTITUDES)
            .cover_map_with(22, |()| "terrain")
            .unwrap();
        let ids: Vec<_> = map.iter().single_ids().collect();

        assert_eq!(volume(ids.iter().map(|(id, _)| *id), 22), 50);
        assert!(ids.iter().all(|(_, value)| **value == "terrain"));
    }

    #[test]
    fn cover_set_removes_duplicates() {
        let dem = dem(3, 2, &ALTITUDES);
        let set = dem.cover_set(22).unwrap();

        assert_eq!(volume(set.iter().single_ids(), 22), 50);

        let set = dem.cover_set(0).unwrap();

        assert_eq!(volume(set.iter().single_ids(), 0), 2);
    }
}
