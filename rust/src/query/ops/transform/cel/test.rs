use alloc::string::{String, ToString};
use alloc::vec::Vec;
use serde::{Deserialize, Serialize};

use crate::{Error, QueryError, SingleId, Source, SpatialIdMap};

fn single_at_x(x: u32) -> SingleId {
    SingleId::new(20, 0, x, 200).unwrap()
}

fn int_table() -> SpatialIdMap<i32> {
    let mut t = SpatialIdMap::new();
    t.insert(single_at_x(10), 1);
    t.insert(single_at_x(11), 15);
    t.insert(single_at_x(12), 30);
    t
}

fn collect_sorted<V: Clone + PartialEq + Send + Sync + 'static>(
    out: SpatialIdMap<V>,
) -> Vec<(u32, V)> {
    let mut rows: Vec<(u32, V)> = out
        .iter()
        .flat_map(|(id, v)| {
            let v = v.clone();
            id.single_ids().map(move |s| (s.x(), v.clone()))
        })
        .collect();
    rows.sort_by_key(|(x, _)| *x);
    rows
}

#[test]
fn filter_values_expr_keeps_matching_values() {
    let out: SpatialIdMap<i32> = int_table()
        .query()
        .filter_values_expr("value >= 15")
        .get(..)
        .collect::<Result<SpatialIdMap<_>, _>>()
        .unwrap();

    assert_eq!(collect_sorted(out), vec![(11, 15), (12, 30)]);
}

#[test]
fn map_values_expr_transforms_and_branches() {
    let out: SpatialIdMap<String> = int_table()
        .query()
        .map_values_expr("value >= 20 ? 'high' : (value >= 10 ? 'mid' : 'low')")
        .get(..)
        .collect::<Result<SpatialIdMap<_>, _>>()
        .unwrap();

    assert_eq!(
        collect_sorted(out),
        vec![
            (10, "low".to_string()),
            (11, "mid".to_string()),
            (12, "high".to_string()),
        ]
    );
}

#[test]
fn filter_map_values_expr_drops_null_and_maps_rest() {
    let out: SpatialIdMap<i32> = int_table()
        .query()
        .filter_map_values_expr("value > 10 ? value * 2 : null")
        .get(..)
        .collect::<Result<SpatialIdMap<_>, _>>()
        .unwrap();

    assert_eq!(collect_sorted(out), vec![(11, 30), (12, 60)]);
}

#[test]
fn expr_works_with_struct_values_and_closures() {
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    struct Cell {
        risk: i32,
        label: String,
    }

    let mut map = SpatialIdMap::new();
    map.insert(
        single_at_x(10),
        Cell {
            risk: 5,
            label: "a".to_string(),
        },
    );
    map.insert(
        single_at_x(11),
        Cell {
            risk: 25,
            label: "b".to_string(),
        },
    );

    let out: SpatialIdMap<String> = map
        .query()
        .filter_values_expr("value.risk >= 10")
        .map_values_expr::<String>("value.label + ':' + string(value.risk)")
        .map_values(|s| s.to_uppercase())
        .get(..)
        .collect::<Result<SpatialIdMap<_>, _>>()
        .unwrap();

    assert_eq!(collect_sorted(out), vec![(11, "B:25".to_string())]);
}

#[test]
fn syntax_error_is_detected_by_validate_and_get() {
    let query = int_table().query().filter_values_expr("value >=");
    assert!(matches!(
        query.validate(),
        Err(Error::Query(QueryError::Transform(_)))
    ));
    assert!(matches!(
        query.get(..).collect::<Result<SpatialIdMap<_>, _>>(),
        Err(Error::Query(QueryError::Transform(_)))
    ));

    let map_query = int_table().query().map_values_expr::<i32>("1 + * 2");
    assert!(matches!(
        map_query.validate(),
        Err(Error::Query(QueryError::Transform(_)))
    ));

    let filter_map_query = int_table()
        .query()
        .filter_map_values_expr::<i32>("(value + 1");
    assert!(matches!(
        filter_map_query.validate(),
        Err(Error::Query(QueryError::Transform(_)))
    ));
}

#[test]
fn type_mismatch_error_on_evaluation() {
    let filter_err = int_table()
        .query()
        .filter_values_expr("value + 1")
        .get(..)
        .collect::<Result<SpatialIdMap<_>, _>>()
        .unwrap_err();
    assert!(matches!(filter_err, Error::Query(QueryError::Transform(_))));

    let map_err = int_table()
        .query()
        .map_values_expr::<i32>("'not_an_int'")
        .get(..)
        .collect::<Result<SpatialIdMap<_>, _>>()
        .unwrap_err();
    assert!(matches!(map_err, Error::Query(QueryError::Transform(_))));

    let filter_map_err = int_table()
        .query()
        .filter_map_values_expr::<i32>("value > 10 ? 'wrong' : null")
        .get(..)
        .collect::<Result<SpatialIdMap<_>, _>>()
        .unwrap_err();
    assert!(matches!(
        filter_map_err,
        Error::Query(QueryError::Transform(_))
    ));
}

#[test]
fn error_propagates_across_chained_expr_calls() {
    let query = int_table()
        .query()
        .filter_values_expr("value >=")
        .map_values_expr::<i32>("value * 2");
    assert!(matches!(
        query.validate(),
        Err(Error::Query(QueryError::Transform(_)))
    ));
}
