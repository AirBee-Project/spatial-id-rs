# 空間ID（`SingleId` / `RangeId` / `FlexId`）言語別メソッド対応表

`SingleId`・`RangeId`・`FlexId` の公開メソッド・プロパティ・定数の言語別対応表。新しい言語を追加したときは列を追加する。

---

## 1. 3型共通

Rust では `SpatialId` トレイトおよび標準トレイト、TypeScript では `SpatialIdBase` および各クラスで提供する。

| 働き | Rust | TypeScript |
|---|---|---|
| 検証して生成する | `new(...)` | `create(...)` |
| 検証せずに生成する | — | `createUnchecked(...)` |
| 文字列から復元する | `FromStr::from_str` (`parse`) | `parse(text)` |
| 文字列表現を返す | `Display` (`to_string`) | `toString()` |
| 値として等しいか判定する | `Eq` / `PartialEq` (`==`) | `equals(other)` |
| `RangeId` へ変換する | `Into<RangeId>` | `toRangeId()` |
| `FlexId` の列へ分解する | `flex_ids()` | `flexIds()` / `[Symbol.iterator]()` |
| `SingleId` の列へ分解する | `single_ids()` | `singleIds()` |
| 空間3軸（F/X/Y）の中心座標を返す | `spatial_center()` | `spatialCenter()` |
| 空間3軸（F/X/Y）の8頂点座標を返す | `spatial_vertices()` | `spatialVertices()` |
| 占有する絶対秒区間 `[start, end)` を返す | `seconds_range()` | `secondsRange()` |
| 時間指定なし（全時間）か判定する | `time_is_whole()` | `timeIsWhole()` |
| 時間指定を外して全時間に戻す | `time_cleared()` | `timeCleared()` |
| 指定した Unix 時刻（秒）を含むか判定する | `time_contains(unix_seconds)` | `timeContains(unixSeconds)` |
| F 方向に指定インデックス移動する | `move_f(by)` | — |
| X 方向に指定インデックス移動する | `move_x(by)` | — |
| Y 方向に指定インデックス移動する | `move_y(by)` | — |
| 空間3軸（F/X/Y）をまとめて移動する | `spatial_shift(df, dx, dy)` | — |
| F 方向の長さ（m）を返す | `length_f_meters()` | — |
| X 方向の長さ（m）を返す | `length_x_meters()` | — |
| Y 方向の長さ（m）を返す | `length_y_meters()` | — |
| 指定ズームレベルでの空間的な親 ID を返す | `spatial_parent_at_zoom(target_z)` | — |
| 自身が `SingleId` なら取り出す | `as_single_id()` | —（`instanceof`） |
| 自身が `RangeId` なら取り出す | `as_range_id()` | —（`instanceof`） |
| 自身が `FlexId` なら取り出す | `as_flex_id()` | —（`instanceof`） |

---

## 2. `SingleId` 固有

| 働き | Rust | TypeScript |
|---|---|---|
| ズームレベル・F/X/Y・時間間隔・時間インデックスを取得する | `z()`, `f()`, `x()`, `y()`, `i()`, `t()` | `z`, `f`, `x`, `y`, `i`, `t` |
| 時間間隔とインデックスで時間を設定する | `time_with(interval, t)` | `timeWith(i, t)` |
| 時間間隔と Unix 時刻（秒）で時間を設定する | `time_with_at(interval, unix_seconds)` | — |
| 占有区間を保ったまま時間間隔を付け替える | `time_relabel(interval)` | — |
| F / X / Y インデックスを書き換える | `set_f(v)`, `set_x(v)`, `set_y(v)` | — |
| 1つ上の親 ID を返す | `spatial_parent()` | — |
| ズーム 0 までの祖先 ID を順に返す | `spatial_parents()` | — |
| 同じ親を持つ他の7つの兄弟 ID を返す | `spatial_siblings()` | — |
| 1つ下の8つの子 ID を返す | `spatial_children()` | — |
| 指定ズームレベルの子 ID を順に返す | `spatial_children_at_zoom(target_z)` | — |
| 面で接する近傍 ID を返す | `spatial_face_neighbors()` | — |
| 辺で接する近傍 ID を返す | `spatial_edge_neighbors()` | — |
| 頂点で接する近傍 ID を返す | `spatial_vertex_neighbors()` | — |
| 面・辺・頂点で接する全近傍 ID を返す | `spatial_all_neighbors()` | — |
| 差集合を `RangeId` の列で返す | `difference(other)` | — |
| 積集合を `RangeId` で返す | `intersection(other)` | — |
| 相手の時空間領域を包含するか判定する | `contains(other)` | — |
| 相手の時空間領域と交差するか判定する | `intersects(other)` | — |
| 空間部分を 12 バイトへ符号化する | `spatial_encode()` | — |
| プレフィックス上限を 12 バイトへ符号化する | `spatial_encode_prefix_max()` | — |
| 12 バイトから復元する | `spatial_decode(bytes)` | — |
| ランダムな `SingleId` を生成する（`rand` feature） | `random()`, `random_at(z)`, `random_within(z_range)`, `random*_using(...)` | — |

---

## 3. `RangeId` 固有

| 働き | Rust | TypeScript |
|---|---|---|
| 全空間・全時間を表す定数 | `WHOLE` | `WHOLE` |
| ズームレベル・F/X/Y 範囲・時間間隔・時間範囲を取得する | `z()`, `f()`, `x()`, `y()`, `i()`, `t()` | `z`, `f`, `x`, `y`, `i`, `t` |
| 時間間隔と範囲（または単一値）で時間を設定する | `time_with(interval, t)` | `timeWith(i, t)` |
| 占有区間を保ったまま時間間隔を付け替える | `time_relabel(interval)` | — |
| F / X / Y の範囲を書き換える | `set_f(v)`, `set_x(v)`, `set_y(v)` | — |
| 指定ズームレベルへ展開した子範囲を返す | `spatial_children_at_zoom(target_z)` | — |
| ランダムな `RangeId` を生成する（`rand` feature） | `random()`, `random_at(z)`, `random_within(z_range)`, `random*_using(...)` | — |

---

## 4. `FlexId` 固有

| 働き | Rust | TypeScript |
|---|---|---|
| 全空間（高度 0 以上 / 未満）を表す定数 | `UPPER_MAX`, `LOWER_MAX` | `UPPER_MAX`, `LOWER_MAX` |
| F / X / Y / T 各軸のズームレベルを取得する | `f_zoomlevel()`, `x_zoomlevel()`, `y_zoomlevel()`, `t_zoomlevel()` | `fZoomlevel`, `xZoomlevel`, `yZoomlevel`, `tZoomlevel` |
| F / X / Y / T 各軸のインデックスを取得する | `f_index()`, `x_index()`, `y_index()`, `t_index()` | `fIndex`, `xIndex`, `yIndex`, `tIndex` |
| 時間軸のズームレベルとインデックスで時間を設定する | `time_with_segment(t_zoom, t_index)` | `timeWithSegment(tZoomLevel, tIndex)` |
| Z-order キー（`u128`）を返す | `zorder_key()` | — |
| 空間3軸で面隣接しているか判定する | `spatial_is_face_neighbor(other)` | — |
| 差集合を `FlexId` の列で返す | `difference(other)` | — |
| 積集合を `FlexId` で返す | `intersection(other)` | — |
| 相手の時空間領域を包含するか判定する | `contains(other)` | — |
| 相手の時空間領域と交差するか判定する | `intersects(other)` | — |
| 指定した `RangeId` と交差するか判定する | `intersects_range(range)` | — |
| バイト列へ符号化・復元する | `ENCODED_LEN`, `encode()`, `decode(bytes)` | — |
| ランダムな `FlexId` を生成する（`rand` feature） | `random()`, `random_at(z)`, `random_within(z_range)`, `random*_using(...)`, `time_random_within_using(...)` | — |
