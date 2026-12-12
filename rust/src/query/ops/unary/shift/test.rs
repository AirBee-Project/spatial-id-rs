use crate::{FlexId, RangeId, Source, SpatialIdMap};
use alloc::vec::Vec;
use proptest::prelude::*;

/// 移動量の組。負の向き、X の周回、F・Y の範囲外を含む。
const DELTAS: [(i32, i32, i32); 6] = [
    (1, 0, 0),
    (0, -3, 0),
    (0, 0, 2),
    (2, 70, -1),
    (-5, -1, 3),
    (200, 0, 0),
];

/// ズーム 3〜6 の混ざった表。粗い要素が細かい要素に合わせて木の中で割られる。
fn arb_shift_entries() -> impl Strategy<Value = Vec<(FlexId, u32)>> {
    prop::collection::vec((FlexId::arb_within(3..=6), 0..4u32), 1..=20)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn shift_partial_get_matches_whole(entries in arb_shift_entries()) {
        let table: SpatialIdMap<u32> = entries.into_iter().collect();
        let target = RangeId::new(4, [-3, 5], [2, 9], [4, 12]).unwrap();
        for (f, x, y) in DELTAS {
            let shifted = || table.clone().query().shift_f(6, f).shift_x(6, x).shift_y(6, y);
            let query = shifted();
            let Ok(expected) = shifted()
                .get(..)
                .collect::<Result<crate::SpatialIdMap<_>, _>>()
            else {
                continue;
            };
            let within = query.get(target).collect::<Result<crate::SpatialIdMap<_>, _>>().unwrap();
            let clip = |t: &SpatialIdMap<u32>| -> SpatialIdMap<u32> {
                t.get(target).map(|(id, v)| (id, *v)).collect()
            };
            prop_assert_eq!(clip(&within), clip(&expected), "({:?})", (f, x, y));
        }
    }
}
