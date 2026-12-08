use criterion::{BatchSize, BenchmarkId, Criterion, criterion_group, criterion_main};
use spatial_id::ZoomLevel;
use spatial_id::query::Source;
use spatial_id::query::merge_policy::Average;

#[path = "../utils.rs"]
mod utils;

fn bench_zoom_out(c: &mut Criterion) {
    let mut group = c.benchmark_group("Unary/ZoomOut");
    group.sample_size(10);
    group.warm_up_time(std::time::Duration::from_millis(500));
    group.measurement_time(std::time::Duration::from_secs(1));

    let table = utils::get_full_data();
    // ズームレベルを24から18まで変化させる（元のデータが24と仮定）
    let levels = [24, 22, 20, 18];

    for &level in &levels {
        group.bench_with_input(BenchmarkId::new("zoom_out_to", level), &level, |b, &lvl| {
            b.iter_batched(
                || table.clone(),
                |t| {
                    let target_level = ZoomLevel::new(lvl).unwrap();
                    t.query()
                        .zoom_out_fxy(target_level, Average)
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

criterion_group!(benches, bench_zoom_out);
criterion_main!(benches);
