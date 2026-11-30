use spatial_id::collection::mem::SpatialIdMap;
use spatial_id::query::Source;

#[tokio::main]
async fn main() {
    let json_str = tokio::fs::read_to_string("sample/riskmap/bldg_risk.json")
        .await
        .unwrap();
    let table: SpatialIdMap<u32> = serde_json::from_str(&json_str).unwrap();

    let result: SpatialIdMap<u32> = table
        .query()
        .shift_x(25, 10)
        .get(..)
        .collect::<Result<_, _>>()
        .unwrap();

    tokio::fs::write("output.json", serde_json::to_string(&result).unwrap())
        .await
        .unwrap();
}
