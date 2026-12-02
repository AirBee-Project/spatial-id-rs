# spatial-id

時空間IDを扱う Rust / TypeScript ライブラリです。
仕様は [4次元時空間情報基盤 ガイドライン（IPA）](https://www.ipa.go.jp/digital/architecture/guidelines/4dspatio-temporal-guideline.html)に準拠しています。

## 機能

### 空間ID・時空間IDの型定義

- `SingleId`: 標準空間ID（例: `25/0/29800549/13205107`）
- `RangeId`: 各次元を範囲で指定した空間IDのまとまり（例: `24/0:3/14900274:14900277/6602553:6602555`）
- `FlexId`: 各軸を2分岐で再帰分割した空間IDのまとまり
- `SpatialIdSet`: 空間IDの集合
- `SpatialIdMap<V>`: 空間IDごとに値を持つマップ

**Rust**

```rust
use spatial_id::{RangeId, SingleId};

// 25/0/29800549/13205107
let id = SingleId::new(25, 0, 29800549, 13205107)?;

// 24/0:3/14900274:14900277/6602553:6602555
let range = RangeId::new(24, [0, 3], [14900274, 14900277], [6602553, 6602555])?;

// 12/0/3638/1614_1800/809712
let id = SingleId::new(12, 0, 3638, 1614)?.time_with(1800, 809712)?;
```

**TypeScript**

```ts
import { RangeId, SingleId } from "@airbee-project/spatial-id/spatial-id";
import { Interval } from "@airbee-project/spatial-id/time";

// 25/0/29800549/13205107
const id = SingleId.create(25, 0, 29800549, 13205107);

// 24/0:3/14900274:14900277/6602553:6602555
const range = RangeId.create(24, [0, 3], [14900274, 14900277], [6602553, 6602555]);

// 12/0/3638/1614_1800/809712
const temporal = SingleId.create(12, 0, 3638, 1614).timeWith(Interval.MINUTES_30, 809712);
```

Rust 版では時間を扱うかどうかを `temporal_id` feature で切り替えます（[詳細](https://github.com/AirBee-Project/spatial-id-rs/blob/main/docs/temporal-id-feature.md)）。

## 図形から空間IDへの高精度な変換

![球と、それが覆う空間ID](https://raw.githubusercontent.com/AirBee-Project/spatial-id-rs/main/docs/images/sphere_cover.jpg)

**Rust**

```rust
use spatial_id::geometry::{Coordinate, CoverSingleIds, Sphere};

let center = Coordinate::new(35.681236, 139.767125, 50.0)?; // 緯度, 経度, 高度[m]
let sphere = Sphere::new(center, 30.0)?;                     // 半径 30 m
let set = sphere.cover_set(25)?;                             // ズームレベル 25 の空間IDの集合
```

**TypeScript**

```ts
import { Coordinate } from "@airbee-project/spatial-id/geometry";
import { SpatialIdSet } from "@airbee-project/spatial-id/collection/mem";

const center = Coordinate.create(35.681236, 139.767125, 50.0);
const id = center.singleId(25);
const set = new SpatialIdSet([id]);
```

Rust 版ではほかの図形も同じように変換できます。

|                      `Coordinate`                      |                         `Line`                         |
| :----------------------------------------------------: | :----------------------------------------------------: |
|  <img src="https://raw.githubusercontent.com/AirBee-Project/spatial-id-rs/main/docs/images/point_cover.jpg" width="360">   |   <img src="https://raw.githubusercontent.com/AirBee-Project/spatial-id-rs/main/docs/images/line_cover.jpg" width="360">   |
|                     **`Triangle`**                     |                     **`Polygon`**                      |
| <img src="https://raw.githubusercontent.com/AirBee-Project/spatial-id-rs/main/docs/images/triangle_cover.jpg" width="360"> | <img src="https://raw.githubusercontent.com/AirBee-Project/spatial-id-rs/main/docs/images/polygon_cover.jpg" width="360">  |
|                      **`Solid`**                       |                     **`Cylinder`**                     |
|  <img src="https://raw.githubusercontent.com/AirBee-Project/spatial-id-rs/main/docs/images/solid_cover.jpg" width="360">   | <img src="https://raw.githubusercontent.com/AirBee-Project/spatial-id-rs/main/docs/images/cylinder_cover.jpg" width="360"> |
|                       **`Tube`**                       |                 **`geojson::GeoJson`**                 |
|   <img src="https://raw.githubusercontent.com/AirBee-Project/spatial-id-rs/main/docs/images/tube_cover.jpg" width="360">   | <img src="https://raw.githubusercontent.com/AirBee-Project/spatial-id-rs/main/docs/images/geojson_cover.jpg" width="360">  |

## 時空間データの加工

例えば、道路と建物のリスク値を、それぞれ押し出して拡散させ、1枚のリスクマップに重ね合わせることができます。

![Query の処理の流れ](https://raw.githubusercontent.com/AirBee-Project/spatial-id-rs/main/docs/images/riskmap_flow.jpg)

**Rust**

```rust
let tran_risk = tran
    .query()
    .extrude_f(25, 0, 50, Max)
    .falloff_x(25, 10, None, FalloffPattern::QuadraticIn, Max)
    .falloff_y(25, 10, None, FalloffPattern::QuadraticIn, Max);

let bldg_risk = bldg
    .query()
    .extrude_f(25, 0, 50, Max)
    .falloff_x(25, 10, None, FalloffPattern::QuadraticIn, Max)
    .falloff_y(25, 10, None, FalloffPattern::QuadraticIn, Max);

let risk = bldg_risk
    .merge(tran_risk, Max)
    .zoom_out(23, Average)
    .filter_values(|v| (0..100).contains(v))
    .get(..)
    .collect::<Result<SpatialIdMap<_>, _>>()?;
```

**TypeScript**

```ts
import { Query } from "@airbee-project/spatial-id/query";

const tranRisk = Query.from(tran)
  .extrudeF(25, 0, 50, "max")
  .falloffX(25, 10, "max", { pattern: "quadraticIn" })
  .falloffY(25, 10, "max", { pattern: "quadraticIn" });

const bldgRisk = Query.from(bldg)
  .extrudeF(25, 0, 50, "max")
  .falloffX(25, 10, "max", { pattern: "quadraticIn" })
  .falloffY(25, 10, "max", { pattern: "quadraticIn" });

const risk = bldgRisk
  .merge(tranRisk, "max")
  .zoomOut(23, "average")
  .filterValues((v) => v >= 0 && v < 100)
  .toMap();
```

![道路と建物のリスク値から作ったドローンリスクマップ](https://raw.githubusercontent.com/AirBee-Project/spatial-id-rs/main/docs/images/riskmap_result.jpg)


## インストール

### Rust

```toml
[dependencies]
spatial-id = "0.1"
```

- `std`（デフォルト）: 標準ライブラリを使う
- `rayon`（デフォルト）: 並列実行
- `temporal_id`（デフォルト）: 時空間ID。無効にすると空間IDのみ
- `unstable`: PLATEAU の CityGML や基盤地図情報の数値標高モデルからの変換など、破壊的変更があり得る API
- `random`: ランダムな空間IDの生成
- `geojson`: GeoJSON からの変換（`std` と `unstable` も有効になる）
- `disk`: ディスク永続化コレクション（`std` と `unstable` も有効になる）
- `http`: HTTP Range リクエストによる読み込み（`std` と `unstable` も有効になる）

### TypeScript

GitHub Releases の tarball からインストールし、モジュールごとのサブパスから import します。

## ライセンス

本ソフトウェアは [The Clear BSD License](LICENSE)（`BSD-3-Clause-Clear`）で提供しています。
このライセンスは特許権の実施を許諾しません。

本ソフトウェアには、国立大学法人筑波大学が特許出願している技術（特願2026-069551）が含まれています。
製品やサービスでの利用など、技術を実施する場合には別途許諾が必要となる場合があります。
詳細は [PATENTS](PATENTS) を、お問い合わせは学生団体AirBeeの[問い合わせフォーム](https://forms.gle/5yP7y213qbUqd989A)をご利用ください。

v0.1.1 以前の版は MIT License で配布されています。
