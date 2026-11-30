use futures_util::TryStreamExt;
use spatial_id::{
    collection::{http, mem},
    query::{FalloffPattern, Source, merge_policy::Max},
};

#[tokio::main]
async fn main() {
    let map: mem::SpatialIdMap<u64> =
        http::SpatialIdMap::<u64>::open("http://s3.airbee.jp/public/test.spi")
            .await
            .unwrap()
            .query()
            .extrude_f(25, 0, 50, Max)
            .falloff_x(25, 100, None, FalloffPattern::Linear, Max)
            .falloff_y(25, 100, None, FalloffPattern::Linear, Max)
            .get(..)
            .try_collect()
            .await
            .unwrap();

    let json_string = serde_json::to_string_pretty(&map).unwrap();

    std::fs::write("./output.json", json_string).unwrap()
}
