use alloc::vec;

use crate::query::traits::UnaryOperator;
use crate::query::{QueryNode, SyncSource};
use crate::{CancellationToken, Error, QueryError, RangeId, SingleId, Source, SpatialIdMap};

#[test]
fn get_cancellable_stops_immediately_when_already_cancelled() {
    let mut table = SpatialIdMap::<i32>::new();
    table.insert(SingleId::new(10, 0, 100, 100).unwrap(), 4);

    let token = CancellationToken::new();
    token.cancel();

    let bounds = vec![RangeId::from(&SingleId::new(10, 0, 100, 100).unwrap())];
    let result = table
        .query()
        .shift_x(10, 1)
        .get_cancellable(bounds, &token)
        .collect::<Result<crate::SpatialIdMap<_>, _>>();

    assert_eq!(result, Err(Error::Query(QueryError::Cancelled)));
}

#[test]
fn get_cancellable_completes_when_not_cancelled() {
    let mut table = SpatialIdMap::<i32>::new();
    table.insert(SingleId::new(10, 0, 100, 100).unwrap(), 4);

    let token = CancellationToken::new();
    let bounds = vec![RangeId::from(&SingleId::new(10, 0, 100, 100).unwrap())];

    let result = table
        .query()
        .get_cancellable(bounds, &token)
        .collect::<Result<crate::SpatialIdMap<_>, _>>()
        .unwrap();
    let values: alloc::vec::Vec<i32> = result.into_iter().map(|(_, v)| v).collect();

    assert_eq!(values, alloc::vec![4]);
}

#[test]
fn cancelling_after_one_side_still_stops_the_query() {
    let mut left = SpatialIdMap::<i32>::new();
    left.insert(SingleId::new(10, 0, 100, 100).unwrap(), 1);
    let mut right = SpatialIdMap::<i32>::new();
    right.insert(SingleId::new(10, 0, 200, 200).unwrap(), 2);

    let token = CancellationToken::new();
    token.cancel();

    let bounds = vec![
        RangeId::from(&SingleId::new(10, 0, 100, 100).unwrap()),
        RangeId::from(&SingleId::new(10, 0, 200, 200).unwrap()),
    ];
    let query = left
        .query()
        .merge(right.query(), crate::query::merge_policy::Sum);

    assert_eq!(
        query
            .get_cancellable(bounds, &token)
            .collect::<Result<crate::SpatialIdMap<_>, _>>(),
        Err(Error::Query(QueryError::Cancelled))
    );
}

#[test]
fn run_unary_chain_checks_cancellation_between_ops() {
    let mut table = SpatialIdMap::<i32>::new();
    table.insert(SingleId::new(10, 0, 100, 100).unwrap(), 4);
    let bounds = [RangeId::new(10, 0, 100, 100).unwrap()];
    let stream = table.read(&bounds, &CancellationToken::new()).unwrap();

    let a = crate::query::ops::unary::shift::Shift::new(10, 0, 1, 0).unwrap();
    let b = crate::query::ops::unary::shift::Shift::new(10, 0, 2, 0).unwrap();
    let ops: [&dyn UnaryOperator<i32>; 2] = [&a, &b];

    let token = CancellationToken::new();
    token.cancel();

    let res = QueryNode::run_unary_chain(&ops, stream, &token);
    assert_eq!(res.err(), Some(Error::Query(QueryError::Cancelled)));
}

#[test]
fn never_cancelled_token_ignores_cancel() {
    let token = CancellationToken::never();
    token.cancel();
    assert!(!token.is_cancelled());
}

#[test]
fn check_amortized_only_checks_periodically() {
    let token = CancellationToken::new();
    token.cancel();

    let mut ctr = 0u32;
    for _ in 0..4095 {
        assert!(token.check_amortized(&mut ctr).is_ok());
    }
    assert_eq!(
        token.check_amortized(&mut ctr),
        Err(Error::Query(QueryError::Cancelled))
    );
}
