//! `disk::SpatialIdMap::insert` のベンチマーク。
//!
//! 時間は criterion で測る。1件あたりのページの読み書きと往復の回数、compact する前と後のファイルの大きさは標準エラーに出す。

#[path = "../spatial_id_set/patterns.rs"]
#[allow(dead_code)]
mod patterns;

use compio::runtime::Runtime;
use criterion::{
    BenchmarkId, Criterion, SamplingMode, Throughput, criterion_group, criterion_main,
};
use serde::Deserialize;
use spatial_id::RangeId;
use spatial_id::collection::disk::{DiskStats, SpatialIdMap};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const COUNTS: &[usize] = &[1_000, 10_000];
/// 大きな木へ入れる場面で、先に入れておく件数。
const BASE_COUNT: usize = 100_000;

type Entries = Vec<(RangeId, u32)>;

/// `bldg_risk.json` の空間IDと値を、ファイルに書かれた順に読む。
///
/// `mem::SpatialIdMap` を経由すると読み込みの時点で結合されて順序も変わるので、JSON から直接読む。
fn bldg_entries() -> Entries {
    #[derive(Deserialize)]
    struct Envelope {
        data: Vec<Data>,
    }
    #[derive(Deserialize)]
    struct Data {
        value: Vec<u32>,
        ids: Vec<Id>,
    }
    #[derive(Deserialize)]
    struct Id {
        z: u8,
        f: Vec<i32>,
        x: Vec<u32>,
        y: Vec<u32>,
        r#ref: usize,
    }
    fn pair<T: Copy>(v: &[T]) -> [T; 2] {
        [v[0], *v.last().unwrap()]
    }

    let json = std::fs::read_to_string("sample/riskmap/bldg_risk.json")
        .expect("sample/riskmap/bldg_risk.json をワークスペースのルートから読めること");
    let envelope: Envelope = serde_json::from_str(&json).unwrap();
    let data = &envelope.data[0];
    data.ids
        .iter()
        .map(|id| {
            let range = RangeId::new(id.z, pair(&id.f), pair(&id.x), pair(&id.y)).unwrap();
            (range, data.value[id.r#ref])
        })
        .collect()
}

fn pattern_entries(pattern: patterns::PatternFn, count: usize) -> Entries {
    pattern(patterns::Z, count)
        .into_iter()
        .map(|id| (RangeId::from(id), 1))
        .collect()
}

fn temp_path(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "spatial-id-bench-disk-{}-{name}.sid",
        std::process::id()
    ))
}

/// 空のファイルを開いて `entries` を順に入れ、insert にかかった時間と、開いた直後の I/O の累計を返す。
async fn fill(path: &Path, entries: &[(RangeId, u32)]) -> (SpatialIdMap<u32>, Duration, DiskStats) {
    let _ = std::fs::remove_file(path);
    let mut map = SpatialIdMap::open(path).await.unwrap();
    let opened = map.stats();
    let start = Instant::now();
    for &(id, value) in entries {
        map.insert(id, value).await.unwrap();
    }
    (map, start.elapsed(), opened)
}

/// `before` から `after` までの I/O を1件あたりで出し、ファイルの大きさを compact する前と後で出す。
fn report(label: &str, inserts: usize, before: DiskStats, after: DiskStats, compacted: u64) {
    let per = |from: u64, to: u64| (to - from) as f64 / inserts as f64;
    let mib = |bytes: u64| bytes as f64 / (1024.0 * 1024.0);
    eprintln!(
        "[disk insert] {label}: per insert: reads {:.2} pages, writes {:.2} pages, round trips {:.2}; \
         file {:.1} MiB (compact: {:.1} MiB)",
        per(before.page_reads, after.page_reads),
        per(before.page_writes, after.page_writes),
        per(before.round_trips, after.round_trips),
        mib(after.file_size),
        mib(compacted),
    );
}

/// 空のファイルへ `entries` を入れたときの I/O とファイルの大きさを出す。
fn report_fill(runtime: &Runtime, label: &str, entries: &[(RangeId, u32)]) {
    runtime.block_on(async {
        let path = temp_path("report");
        let (mut map, _, opened) = fill(&path, entries).await;
        let inserted = map.stats();
        map.compact().await.unwrap();
        report(
            label,
            entries.len(),
            opened,
            inserted,
            map.stats().file_size,
        );
        map.close().await.unwrap();
        let _ = std::fs::remove_file(&path);
    });
}

/// 空のファイルへ N 件を入れる。
fn bench_fill(c: &mut Criterion) {
    let runtime = Runtime::new().unwrap();
    let bldg = bldg_entries();
    let mut cases: Vec<(&str, Entries)> = Vec::new();
    for &count in COUNTS {
        cases.push(("Dense", pattern_entries(patterns::dense_cluster, count)));
        cases.push(("Sparse", pattern_entries(patterns::sparse_random, count)));
        cases.push(("Bldg", bldg[..count].to_vec()));
    }

    for (name, entries) in &cases {
        report_fill(&runtime, &format!("{name}/{}", entries.len()), entries);
    }

    let path = temp_path("fill");
    for (name, entries) in &cases {
        let mut group = c.benchmark_group(format!("DiskMap/Insert/{name}"));
        // 1回で数秒かかるので、標本ごとの繰り返しを増やさない
        group
            .sampling_mode(SamplingMode::Flat)
            .sample_size(10)
            .measurement_time(Duration::from_secs(10))
            .throughput(Throughput::Elements(entries.len() as u64));
        group.bench_with_input(
            BenchmarkId::from_parameter(entries.len()),
            entries,
            |b, entries| {
                b.iter_custom(|iters| {
                    runtime.block_on(async {
                        let mut total = Duration::ZERO;
                        for _ in 0..iters {
                            let (map, elapsed, _) = fill(&path, entries).await;
                            total += elapsed;
                            map.close().await.unwrap();
                        }
                        total
                    })
                });
            },
        );
        group.finish();
    }
    let _ = std::fs::remove_file(&path);
}

/// `bldg_risk.json` の先頭 [`BASE_COUNT`] 件を入れて compact したファイルへ、続きを1件ずつ入れる。
fn bench_into_large(c: &mut Criterion) {
    let runtime = Runtime::new().unwrap();
    let bldg = bldg_entries();
    let (base, rest) = bldg.split_at(BASE_COUNT);
    let path = temp_path("large");

    let mut map = runtime.block_on(async {
        let (mut map, _, opened) = fill(&path, base).await;
        map.commit().await.unwrap();
        let inserted = map.stats();
        map.compact().await.unwrap();
        report(
            &format!("Bldg base/{BASE_COUNT}"),
            base.len(),
            opened,
            inserted,
            map.stats().file_size,
        );
        map
    });

    let before = map.stats();
    let mut next = 0;
    let mut group = c.benchmark_group("DiskMap/InsertIntoLarge");
    group.throughput(Throughput::Elements(1));
    group.bench_function(BenchmarkId::new("Bldg", BASE_COUNT), |b| {
        b.iter_custom(|iters| {
            runtime.block_on(async {
                let start = Instant::now();
                for _ in 0..iters {
                    let (id, value) = rest[next % rest.len()];
                    map.insert(id, value).await.unwrap();
                    next += 1;
                }
                start.elapsed()
            })
        });
    });
    group.finish();

    runtime.block_on(async {
        let inserted = map.stats();
        map.compact().await.unwrap();
        report(
            &format!("Bldg into {BASE_COUNT}"),
            next,
            before,
            inserted,
            map.stats().file_size,
        );
        map.close().await.unwrap();
    });
    let _ = std::fs::remove_file(&path);
}

criterion_group!(benches, bench_fill, bench_into_large);
criterion_main!(benches);
