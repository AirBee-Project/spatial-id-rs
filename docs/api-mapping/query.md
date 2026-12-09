# クエリ（`Query`）言語別メソッド対応表

`Query` の公開メソッドと、引数に渡す型・値の言語別対応表。新しい言語を追加したときは列を追加する。

空間の軸に作用する演算の名前は「動作_軸」とし、作用する軸を接尾辞で表す（`_f`・`_x`・`_y`、3軸まとめてなら `_fxy`）。TypeScript では camelCase にする（`shiftFxy`、`zoomOutFxy`）。

---

## 1. 作成

| 働き | Rust | TypeScript |
|---|---|---|
| 入力源から `Query` を作る | `source.query()`, `Query::from(source)` | `source.query()`, `Query.from(source)` |
| 同期で評価できる入力源だけを含む | `Query<V, ReadSync>` | `Query<V, ReadSync>` |
| 非同期でしか評価できない入力源（HTTP など）を含む | `Query<V, ReadAsync>` | `Query<V, ReadAsync>` |
| 独自の入力源を実装する | `Source`, `SyncSource` トレイト | — |

`source.query()` を使うには、Rust では `Source` トレイトを、TypeScript では `query` モジュールを import する。

---

## 2. 空間の演算

| 働き | Rust | TypeScript |
|---|---|---|
| F・X・Y 方向へまとめて平行移動する | `shift_fxy(z, f, x, y)` | `shiftFxy(z, f, x, y)` |
| F 方向へ平行移動する | `shift_f(z, index)` | `shiftF(z, index)` |
| X 方向へ平行移動する | `shift_x(z, index)` | `shiftX(z, index)` |
| Y 方向へ平行移動する | `shift_y(z, index)` | `shiftY(z, index)` |
| 空間3軸のズームレベルを下げ、同じ親にまとまる値を1つにする | `zoom_out_fxy(z, policy)` | `zoomOutFxy(z, policy)` |
| F 方向へ押し出す | `extrude_f(z, start_f, end_f, policy)` | `extrudeF(z, start, end, policy)` |
| X 方向へ押し出す | `extrude_x(z, start_x, end_x, policy)` | `extrudeX(z, start, end, policy)` |
| Y 方向へ押し出す | `extrude_y(z, start_y, end_y, policy)` | `extrudeY(z, start, end, policy)` |
| F 方向へ値を減らしながら広げる | `falloff_f(z, radius, direction, pattern, policy)` | `falloffF(z, radius, policy, { direction, pattern })` |
| X 方向へ値を減らしながら広げる | `falloff_x(z, radius, direction, pattern, policy)` | `falloffX(z, radius, policy, { direction, pattern })` |
| Y 方向へ値を減らしながら広げる | `falloff_y(z, radius, direction, pattern, policy)` | `falloffY(z, radius, policy, { direction, pattern })` |

`falloff_*` の `direction` は Rust では `Option<Side>`（`None` で両側）、TypeScript では `"lower"` / `"upper"`（省くと両側）で渡す。

---

## 3. 値と ID の変換

| 働き | Rust | TypeScript |
|---|---|---|
| ID と値で絞り込む | `filter(f)` | `filter(f)` |
| 値で絞り込む | `filter_values(f)` | `filterValues(f)` |
| ID と値から値を写す | `map(f)` | `map(f)` |
| 値を写す | `map_values(f)` | `mapValues(f)` |
| ID と値から値を写し、`None` / `undefined` の要素を取り除く | `filter_map(f)` | `filterMap(f)` |
| 失敗しうる写像で ID と値から値を写す | `try_filter_map(f)` | — |

---

## 4. 二項演算

| 働き | Rust | TypeScript |
|---|---|---|
| 重ね合わせ、重なる部分の値を `policy` で1つにする | `merge(other, policy)` | `merge(other, policy)` |

---

## 5. 評価

| 働き | Rust | TypeScript |
|---|---|---|
| パラメーターがすべて正しいかを確かめる | `validate()` | `validate()` |
| 評価し、`targets` の中にある部分を返す | `get(targets)` | `get(targets?)` |
| 評価し、`targets` と重なる要素を切り取らずに返す | `get_overlapping(targets)` | `getOverlapping(targets?)` |
| 評価を途中で打ち切れるようにする | `get_cancellable(targets, token)`, `get_overlapping_cancellable(targets, token)`（`CancellationToken`） | `get(targets, { signal })`, `getOverlapping(targets, { signal })`（`AbortSignal`） |
| 結果を `FlexId` で受け取る | `QueryOutput::flex_ids()` | `SpatialIdIter.flexIds()` |
| 結果を `SingleId` に展開して受け取る | `QueryOutput::single_ids()` | `SpatialIdIter.singleIds()` |
| 全体を評価して `SpatialIdMap` にする | `get(..).collect::<Result<SpatialIdMap<_>, _>>()` | `toMap(options?)` |
| 全体を評価して `SpatialIdSet` にする | `get(..).collect::<Result<SpatialIdSet, _>>()`（値が `()` のとき） | `toSet(options?)` |
| `ReadAsync` の `Query` を評価する | `QueryOutput` を `Stream` として読む | 評価の結果を `Promise` で受け取る |

---

## 6. JSON への保存

`unstable` feature で使える。値の型は `()`、`bool`、整数、`String` だけで、関数を受け取る演算（`filter`、`map` など）を含む `Query` は保存できない。入力源は名前と値の型名で書き、ファイルや URL から開いた入力源はその場所も既定の場所として書く。

| 働き | Rust | TypeScript |
|---|---|---|
| 入力源に JSON で使う名前を付ける | `named(name)` | — |
| `Query` を保存できる形にする（失敗しうる） | `QueryPlan::try_from(&query)` | — |
| JSON に書き出す | `serde_json::to_string(&plan)`（`QueryPlan` は `Serialize`） | — |
| JSON を読み込む（入力源はまだ開かない） | `serde_json::from_str::<QueryPlan<V>>(json)`（`QueryPlan` は `Deserialize`） | — |
| 入力源の名前と既定の場所の一覧 | `plan.sources()` | — |
| 入力源をコレクションに差し替える | `plan.source(name, source)` | — |
| 差し替えなかった入力源を既定の場所から開き、`Query` にする（URL の入力源を含むときは `ReadAsync`） | `plan.build().await` | — |

既定の場所のファイルを開くには `disk` feature が、URL を開くには `http` feature が要る。

## 7. 引数に渡す型・値

### 7.1 `MergePolicy`

| 働き | Rust | TypeScript |
|---|---|---|
| 後から来た値で上書きする | `Overwrite` | `"overwrite"` |
| 先にあった値を残す | `KeepExisting` | `"keepExisting"` |
| 合計し、整数型では型の最大値で止める | `Sum` | `"sum"` |
| 最大値を取る | `Max` | `"max"` |
| 最小値を取る | `Min` | `"min"` |
| 平均を取る | `Average` | `"average"` |
| 先にあった値から引き、0 を下回るときは 0 にする | `SaturatingSub` | `"saturatingSub"` |

TypeScript では、`"overwrite"` と `"keepExisting"` のほかは値が数値の `Query` でだけ使える。

### 7.2 `FalloffPattern`

| 働き | Rust | TypeScript |
|---|---|---|
| 距離に比例して減らす | `FalloffPattern::Linear` | `"linear"` |
| 近くではゆっくり、遠くで急に減らす | `FalloffPattern::QuadraticIn` | `"quadraticIn"` |
| 近くで急に、遠くではゆっくり減らす | `FalloffPattern::QuadraticOut` | `"quadraticOut"` |
