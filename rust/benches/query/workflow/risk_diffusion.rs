use criterion::{BatchSize, Criterion, criterion_group, criterion_main};
use spatial_id::Side::Upper;
use spatial_id::collection::mem::SpatialIdMap;
use spatial_id::query::merge_policy::Max;
use spatial_id::query::{FalloffPattern, Source};

#[path = "../utils.rs"]
mod utils;

/// ユーザー定義のクエリ。ここにベンチマークしたいクエリを一度だけ記述してください。
fn run_query(table: SpatialIdMap<u32>) -> SpatialIdMap<u32> {
    table
        .query()
        .zoom_out_fxy(22, Max)
        .falloff_f(25, 10, Some(Upper), FalloffPattern::Linear, Max)
        .falloff_x(25, 10, None, FalloffPattern::Linear, Max)
        .falloff_y(25, 10, None, FalloffPattern::Linear, Max)
        .get(..)
        .collect::<Result<spatial_id::collection::mem::SpatialIdMap<_>, _>>()
        .unwrap()
}

fn bench_risk_diffusion(c: &mut Criterion) {
    let mut group = c.benchmark_group("Workflow/RiskDiffusion");
    group.sample_size(10);
    group.warm_up_time(std::time::Duration::from_millis(500));
    group.measurement_time(std::time::Duration::from_secs(1));

    let table = utils::get_full_data();

    let result = run_query(table.clone());
    utils::save_result_json("risk_diffusion", &result);

    group.bench_function("custom_query", |b| {
        b.iter_batched(|| table.clone(), run_query, BatchSize::SmallInput);
    });
    group.finish();
}

criterion_group!(benches, bench_risk_diffusion);
criterion_main!(benches);
