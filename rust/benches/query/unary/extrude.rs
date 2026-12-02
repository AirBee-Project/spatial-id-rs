use criterion::{BatchSize, BenchmarkId, Criterion, criterion_group, criterion_main};
use spatial_id::query::Source;
use spatial_id::query::merge_policy::Max;

#[path = "../utils.rs"]
mod utils;

fn bench_extrude(c: &mut Criterion) {
    let mut group = c.benchmark_group("Unary/Extrude");
    group.sample_size(10);
    group.warm_up_time(std::time::Duration::from_millis(500));
    group.measurement_time(std::time::Duration::from_secs(1));

    let table = utils::get_full_data();
    let distances: [i32; 4] = [1, 5, 10, 15];

    // 個別の次元で行う関数 (X)
    for &dist in &distances {
        group.bench_with_input(BenchmarkId::new("extrude_x", dist), &dist, |b, &d| {
            b.iter_batched(
                || table.clone(),
                |t| {
                    t.query()
                        .extrude_x(24, 0, d as u32, Max)
                        .get(..)
                        .collect::<Result<spatial_id::collection::mem::SpatialIdMap<_>, _>>()
                        .unwrap()
                },
                BatchSize::SmallInput,
            );
        });
    }

    // 個別の次元で行う関数 (Y)
    for &dist in &distances {
        group.bench_with_input(BenchmarkId::new("extrude_y", dist), &dist, |b, &d| {
            b.iter_batched(
                || table.clone(),
                |t| {
                    t.query()
                        .extrude_y(24, 0, d as u32, Max)
                        .get(..)
                        .collect::<Result<spatial_id::collection::mem::SpatialIdMap<_>, _>>()
                        .unwrap()
                },
                BatchSize::SmallInput,
            );
        });
    }

    // 個別の次元で行う関数 (F)
    for &dist in &distances {
        group.bench_with_input(BenchmarkId::new("extrude_f", dist), &dist, |b, &d| {
            b.iter_batched(
                || table.clone(),
                |t| {
                    t.query()
                        .extrude_f(24, 0, d, Max)
                        .get(..)
                        .collect::<Result<spatial_id::collection::mem::SpatialIdMap<_>, _>>()
                        .unwrap()
                },
                BatchSize::SmallInput,
            );
        });
    }

    // 全ての次元で行う関数
    for &dist in &distances {
        group.bench_with_input(BenchmarkId::new("extrude_all", dist), &dist, |b, &d| {
            b.iter_batched(
                || table.clone(),
                |t| {
                    t.query()
                        .extrude_x(24, 0, d as u32, Max)
                        .extrude_y(24, 0, d as u32, Max)
                        .extrude_f(24, 0, d, Max)
                        .get(..)
                        .collect::<Result<spatial_id::collection::mem::SpatialIdMap<_>, _>>()
                        .unwrap()
                },
                BatchSize::SmallInput,
            );
        });
    }

    group.finish();
}

criterion_group!(benches, bench_extrude);
criterion_main!(benches);
