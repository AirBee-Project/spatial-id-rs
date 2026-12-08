# ジオメトリ（`Point` / `Shape` / `Epsilon`）言語別メソッド対応表

`geometry` モジュールの点・図形・許容誤差・フォーマットの公開メソッド・プロパティ・定数の言語別対応表。新しい言語を追加したときは列を追加する。

---

## 1. 空間ID変換（`CoverSingleIds` / `CoverRangeIds`）

Rust では `CoverSingleIds`・`CoverRangeIds` トレイト、TypeScript では各クラス（`Point`・`Shape`・`Tube`）のメソッドとして提供する。

| 働き | Rust | TypeScript |
|---|---|---|
| 覆う `SingleId` を返す | `cover_single_ids(z)` | `coverSingleIds(z)` |
| 覆う `SingleId` を値と組にして返す | `cover_single_ids_with(z, f)`, `cover_single_ids_with_value(z)` | — |
| 覆う空間IDを `SpatialIdSet` にまとめる | `cover_set(z)` | — |
| 覆う空間IDを値と組にして `SpatialIdMap` にまとめる | `cover_map(z)`, `cover_map_with(z, f)` | — |
| 覆う `RangeId` を返す（`Solid`・`Cylinder` など） | `cover_range_ids(z)` | `coverRangeIds(z)` |
| 覆う `RangeId` を値と組にして返す | `cover_range_ids_with(z, f)`, `cover_range_ids_with_value(z)` | — |

---

## 2. 点（`Point` / `Coordinate` / `Ecef` / `FractionalId`）

### 2.1 `Point` 共通

Rust では `Point` トレイト、TypeScript では `Point` 抽象クラスで提供する。

| 働き | Rust | TypeScript |
|---|---|---|
| `Ecef` へ変換する | `Into<Ecef>` | `toEcef()` |
| 指定ズームレベルの `FractionalId` へ変換する | `fractional_id(z)` | `fractionalId(z)` |
| 指定ズームレベルの `SingleId` へ変換する | `single_id(z)` | `singleId(z)` |
| 指定ズームレベルの `RangeId` へ変換する | `range_id(z)` | `rangeId(z)` |
| 2点間の距離が `epsilon` 以内か判定する | `eq_epsilon(other, epsilon)` | `eqEpsilon(other, epsilon)` |

### 2.2 `Coordinate`

| 働き | Rust | TypeScript |
|---|---|---|
| 検証して生成する | `new(latitude, longitude, altitude)` | `create(latitude, longitude, altitude)` |
| 検証せずに生成する | — | `createUnchecked(latitude, longitude, altitude)` |
| 緯度・経度・高度を取得する | `latitude()`, `longitude()`, `altitude()` | `latitude`, `longitude`, `altitude` |
| 緯度・経度・高度を変更する / 差し替える | `set_latitude(v)`, `set_longitude(v)`, `set_altitude(v)` | `withLatitude(v)`, `withLongitude(v)`, `withAltitude(v)` |
| 2点間のユークリッド距離（m）を返す | `distance(other)` | `distance(other)` |
| 座標群の重心を返す | `centroid(coordinates)` | `centroid(coordinates)` |
| 値として等しいか判定する | `PartialEq` (`==`) | `equals(other)` |
| 文字列表現を返す | `Display` (`to_string`) | `toString()` |

### 2.3 `Ecef`

| 働き | Rust | TypeScript |
|---|---|---|
| 検証して生成する | `new(x, y, z)` | `create(x, y, z)` |
| 検証せずに生成する | — | `createUnchecked(x, y, z)` |
| X・Y・Z 座標（m）を取得する | `x()`, `y()`, `z()` | `x`, `y`, `z` |
| X・Y・Z 座標を変更する / 差し替える | `set_x(v)`, `set_y(v)`, `set_z(v)` | `withX(v)`, `withY(v)`, `withZ(v)` |
| 2点間のユークリッド距離（m）を返す | `distance(other)` | `distance(other)` |
| 原点からの距離の2乗を返す | `norm_squared()` | `normSquared()` |
| `Coordinate` へ変換する | `From<Ecef> for Coordinate` | `toCoordinate()` |
| 文字列表現を返す | `Display` (`to_string`) | `toString()` |

### 2.4 `FractionalId`

| 働き | Rust | TypeScript |
|---|---|---|
| 検証して生成する | `new(z, f, x, y)` | `create(z, f, x, y)` |
| ズームレベル・F/X/Y を取得する | `z()`, `f()`, `x()`, `y()` | `z`, `f`, `x`, `y` |
| F・X・Y を変更する / 差し替える | `set_f(v)`, `set_x(v)`, `set_y(v)` | `withF(v)`, `withX(v)`, `withY(v)` |
| 切り捨てて `SingleId` にする | `round_to_single_id()` | `roundToSingleId()` |
| ズームレベルを変えた `FractionalId` を返す | `into_another_zoomlevel(z)` | `intoAnotherZoomlevel(z)` |
| `Coordinate` へ変換する | `From<FractionalId> for Coordinate` | `toCoordinate()` |
| 文字列表現を返す | `Display` (`to_string`) | `toString()` |

---

## 3. 許容誤差（`Epsilon`）

| 働き | Rust | TypeScript |
|---|---|---|
| 既定の許容誤差（1 µm） | `DEFAULT` | `DEFAULT` |
| 許容誤差ゼロ | `ZERO` | `ZERO` |
| メートル単位の値から生成する | `from_meters(meters)` | `fromMeters(meters)` |
| メートル単位の値を返す | `as_meters()` | `asMeters()` |
| 文字列表現を返す | `Display` (`to_string`) | `toString()` |

---

## 4. 図形（`Shape`）

### 4.1 図形共通・分解

Rust では `Shape`・`ExpandCoordinates`・`ExpandLines`・`ExpandTriangles`・`ExpandPolygons` トレイト、TypeScript では `Shape` 抽象クラスおよび各クラスのメソッドとして提供する。

| 働き | Rust | TypeScript |
|---|---|---|
| 図形の中心座標を返す | `center()` | `center()` |
| `Coordinate` の列へ分解する | `expand_coordinates()` | `expandCoordinates()` |
| `Line` の列へ分解する | `expand_lines()` | `expandLines()` |
| `Triangle` の列へ分解する | `expand_triangles()` | `expandTriangles()` |
| `Polygon` の列へ分解する | `expand_polygons()` | `expandPolygons()` |

### 4.2 `Line`

| 働き | Rust | TypeScript |
|---|---|---|
| 両端の座標から生成する | `new(points)` | `create(points)` |
| 両端の座標を取得する | `points()` | `points` |

### 4.3 `Triangle`

| 働き | Rust | TypeScript |
|---|---|---|
| 3頂点の座標から生成する | `new(points)` | `create(points)` |
| 3頂点の座標を取得する | `points()` | `points` |
| 面積（m²）を返す | `area()` | `area()` |

### 4.4 `Polygon`

| 働き | Rust | TypeScript |
|---|---|---|
| 頂点の列から生成する | `new(raw_points)`, `new_epsilon(raw_points, epsilon)` | `create(rawPoints, epsilon?)` |
| 頂点の列を取得する | `vertices()` | `vertices` |
| 別の `Polygon` と同一平面上にあるか判定する | `is_coplanar(other)`, `is_coplanar_epsilon(other, epsilon)` | — |

### 4.5 `Solid`

| 働き | Rust | TypeScript |
|---|---|---|
| 面の集まりから生成する | `new(polygons)`, `new_epsilon(polygons, epsilon)` | `create(polygons, epsilon?)` |
| 面を構成する `Polygon` の列を取得する | `expand_polygons()` | `polygons`, `expandPolygons()` |
| 全体を三角形分割したリストを返す | `triangles()` | `expandTriangles()` |

### 4.6 `Sphere`

| 働き | Rust | TypeScript |
|---|---|---|
| 中心と半径（m）から生成する | `new(center, radius_m)` | `create(center, radiusM)` |
| 半径（m）を取得する | — | `radiusM` |

### 4.7 `Cylinder`

| 働き | Rust | TypeScript |
|---|---|---|
| 両端の中心と半径（m）から生成する | `new(start, end, radius_m)` | `create(start, end, radiusM)` |
| 両端の中心・半径（m）を取得する | `start()`, `end()`, `radius_m()` | `start`, `end`, `radiusM` |
| 57角柱で近似した `Solid` を返す | — | `roughSolid()` |
| 指定ズームレベルに応じた近似面を返す | `rough_surfaces_with_z(z)` | `roughSurfacesWithZ(z)` |

### 4.8 `Tube`

| 働き | Rust | TypeScript |
|---|---|---|
| 折れ線の頂点と半径（m）から生成する | `new(points, radius_m)` | `create(points, radiusM)` |
| 頂点・半径（m）を取得する | `points()`, `radius_m()` | `points`, `radiusM` |

---

## 5. 地理空間フォーマット（`format`）

| フォーマット | Rust | TypeScript |
|---|---|---|
| 穴あき多角形 | `format::HoledPolygon`（`unstable`） | — |
| 標準地域メッシュ | `format::RegionMesh`（`unstable`） | — |
| DEM（基盤地図情報 数値標高モデル） | `format::Dem`（`unstable`） | — |
| GeoJSON | `geojson::GeoJson` へのトレイト実装（`geojson` feature） | — |
| PLATEAU（建築物・道路） | `format::plateau`（`unstable`） | — |
