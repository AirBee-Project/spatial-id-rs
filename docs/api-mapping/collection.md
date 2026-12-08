# コレクション（`SpatialIdMap` / `SpatialIdSet` / `SpatialIdIter`）言語別メソッド対応表

`SpatialIdMap`・`SpatialIdSet`・`SpatialIdIter` の公開メソッドの言語・バックエンド別対応表。新しい言語やバックエンドを追加したときは列を追加する。

---

## 1. `SpatialIdMap`

| 働き | Rust (`mem`) | Rust (`disk`) | Rust (`http`) | TypeScript (`mem`) | TypeScript (`http`) |
|---|---|---|---|---|---|
| 新規作成 / 開く | `new()` | `open(path)` | `open(url)`, `open_with_client(client, url)` | `new SpatialIdMap(...)`, `create(...)` | `open(url, valueType)` |
| `SpatialIdSet` から変換する | `From<SpatialIdSet>`, `From<&SpatialIdSet>` | `From<SpatialIdSet>` | `From<SpatialIdSet>` | `from(set)` | — |
| JSON との相互変換 | `Serialize` / `Deserialize` | — | — | `toJSON()`, `fromJSON(json)` | — |
| 指定領域へ値を挿入する（上書き） | `insert(target, value)` | `insert(target, value)` | — | `insert(id, value)` | — |
| 値がない領域にだけ挿入する（既存優先） | `upsert(target, value)` | `upsert(target, value)` | — | — | — |
| 衝突解決関数を指定して挿入する | `insert_with(...)`, `insert_with_flex_ids(...)` | — | — | — | — |
| 衝突解決関数を指定して別マップを結合する | `merge_with(other, resolve)` | — | — | — | — |
| 重なる部分を切り取って取得する | `get(target)` | `get(target)` | `get(target)` | `get(id)` | `get(id)` |
| 重なる要素を切り取らずに取得する | `get_overlapping(target)` | `get_overlapping(target)` | `get_overlapping(target)` | `getOverlapping(id)` | `getOverlapping(id)` |
| 重なる部分を切り取って削除し返す | `remove(target)` | `remove(target)` | — | `remove(id)` | — |
| 重なる要素を切り取らずに削除し返す | `remove_overlapping(target)` | — | — | `removeOverlapping(id)` | — |
| 面で接する要素を取得する | `spatial_face_neighbors(target)` | — | — | `spatialFaceNeighbors(id)` | — |
| 時間方向に同値の要素を結合して読み出す | `reconstructed_time_ranges(allowed)` | `reconstructed_time_ranges(allowed)` | `reconstructed_time_ranges(allowed)` | `reconstructedTimeRanges(allowed)` | `reconstructedTimeRanges(allowed)` |
| 全要素を `SingleId` に展開して読み出す | `flat_single_ids(allowed)` | `flat_single_ids(allowed)` | `flat_single_ids(allowed)` | `flatSingleIds(allowed)` | `flatSingleIds(allowed)` |
| 和集合を作る | `union(other)` | — | — | `union(other)` | — |
| 積集合を作る | `intersection(other)` | — | — | `intersection(other)` | — |
| 差集合を作る | `difference(other)` | — | — | `difference(other)` | — |
| 全要素を走査する | `iter()`, `IntoIterator` | `iter()`, `IntoIterator` | — | `iter()`, `[Symbol.iterator]()` | — |
| 要素数を返す | `count()` | `count()` | `count()` | `count()` | `count()` |
| 空かどうかを判定する | `is_empty()` | `is_empty()` | `is_empty()` | `isEmpty()` | `isEmpty()` |
| 格納されている最大ズームレベルを返す | `max_zoomlevel()` | `max_zoomlevel()` | `max_zoomlevel()` | — | — |
| 格納されている値の最小・最大を返す | `value_range()` | `value_range()` | `value_range()` | — | — |
| 値の範囲・集合でフィルタする | `filter_range(range)`, `filter_values(values)` | — | — | — | — |
| 指定領域のシャードを2分割する | `split_shard(region)` | — | — | — | — |
| 全要素を削除する | `clear()` | `clear()` | — | `clear()` | — |
| 内部構造を圧縮・最適化する | `compact()` | `compact()` | — | — | — |
| 変更を確定 / 破棄 / クローズする | — | `commit()`, `abort()`, `close()` | — | — | — |
| I/O 統計・ファイルサイズを返す | — | `stats()`, `file_size()` | — | — | — |
| Wasm リソースを解放する | — | — | — | `[Symbol.dispose]()` | `[Symbol.dispose]()` |

---

## 2. `SpatialIdSet`

| 働き | Rust (`mem`) | Rust (`disk`) | Rust (`http`) | TypeScript (`mem`) | TypeScript (`http`) |
|---|---|---|---|---|---|
| 新規作成 / 開く | `new()` | `open(path)` | `open(url)`, `open_with_client(client, url)` | `new SpatialIdSet(...)`, `create(...)` | `open(url)` |
| `SpatialIdMap` から変換する | `From<SpatialIdMap<V>>`, `From<&SpatialIdMap<V>>` | `From<SpatialIdMap<()>>` | `From<SpatialIdMap<()>>` | `from(map)` | — |
| JSON との相互変換 | `Serialize` / `Deserialize` | — | — | `toJSON()`, `fromJSON(json)` | — |
| 指定領域を挿入する | `insert(target)` | `insert(target)` | — | `insert(id)` | — |
| 重なる部分を切り取って取得する | `get(target)` | `get(target)` | `get(target)` | `get(id)` | `get(id)` |
| 重なる要素を切り取らずに取得する | `get_overlapping(target)` | `get_overlapping(target)` | `get_overlapping(target)` | `getOverlapping(id)` | `getOverlapping(id)` |
| 重なる部分を切り取って削除し返す | `remove(target)` | `remove(target)` | — | `remove(id)` | — |
| 重なる要素を切り取らずに削除し返す | `remove_overlapping(target)` | — | — | `removeOverlapping(id)` | — |
| 面で接する要素を取得する | `spatial_face_neighbors(target)` | — | — | `spatialFaceNeighbors(id)` | — |
| 時間方向に連続する要素を結合して読み出す | `reconstructed_time_ranges(allowed)` | `reconstructed_time_ranges(allowed)` | `reconstructed_time_ranges(allowed)` | `reconstructedTimeRanges(allowed)` | `reconstructedTimeRanges(allowed)` |
| 全要素を `SingleId` に展開して読み出す | `flat_single_ids(allowed)` | `flat_single_ids(allowed)` | `flat_single_ids(allowed)` | `flatSingleIds(allowed)` | `flatSingleIds(allowed)` |
| 和集合を作る | `\|` (`BitOr`) | — | — | `union(other)` | — |
| 積集合を作る | `&` (`BitAnd`) | — | — | `intersection(other)` | — |
| 差集合を作る | `-` (`Sub`) | — | — | `difference(other)` | — |
| 全要素を走査する | `iter()`, `IntoIterator` | `iter()`, `IntoIterator` | — | `iter()`, `[Symbol.iterator]()` | — |
| 要素数を返す | `count()` | `count()` | `count()` | `count()` | `count()` |
| 空かどうかを判定する | `is_empty()` | `is_empty()` | `is_empty()` | `isEmpty()` | `isEmpty()` |
| 格納されている最大ズームレベルを返す | `max_zoomlevel()` | `max_zoomlevel()` | `max_zoomlevel()` | — | — |
| 全要素を削除する | `clear()` | `clear()` | — | `clear()` | — |
| 内部構造を圧縮・最適化する | `compact()` | `compact()` | — | — | — |
| 変更を確定 / 破棄 / クローズする | — | `commit()`, `abort()`, `close()` | — | — | — |
| I/O 統計・ファイルサイズを返す | — | `stats()`, `file_size()` | — | — | — |
| Wasm リソースを解放する | — | — | — | `[Symbol.dispose]()` | `[Symbol.dispose]()` |

---

## 3. `SpatialIdIter`

| 働き | Rust | TypeScript |
|---|---|---|
| `RangeId`（既定）として走査する | `Iterator` | `[Symbol.iterator]()` |
| 内部の `FlexId` のまま走査する | `flex_ids()` | `flexIds()` |
| `SingleId` に展開して走査する | `single_ids()` | `singleIds()` |
