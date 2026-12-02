/**
 * メモリに持つ時空間 ID の集合とマップ。
 *
 * - {@link SpatialIdSet}: 時空間 ID の集合
 * - {@link SpatialIdMap}: 時空間 ID の場所ごとに値を持つマップ
 *
 * 重なる ID を挿入しても、同じ場所を二重には持たない。取り出すときは {@link spatial-id!RangeId} で返す。
 *
 * ```ts
 * const set = new SpatialIdSet([SingleId.create(4, 3, 2, 1)]);
 * set.insert(RangeId.create(4, 3, [2, 3], 1));
 * console.log([...set.get(SingleId.create(4, 3, 3, 1))].map(String)); // ["4/3/3/1"]
 *
 * const map = new SpatialIdMap<number>();
 * map.insert(SingleId.create(4, 3, 2, 1), 10);
 * for (const [id, value] of map) {
 *   console.log(id.toString(), value);
 * }
 * ```
 *
 * {@link SpatialIdSet.toJSON} と {@link SpatialIdSet.fromJSON} で、[時空間データスキーマ](https://airbee-project.github.io/schemas/json/v1.0.json) の JSON と相互に変換できる。
 *
 * ```ts
 * const text = JSON.stringify(map);
 * const restored = SpatialIdMap.fromJSON<number>(JSON.parse(text));
 * ```
 *
 * @disableGroups
 * @sortStrategy documents-first
 * @module
 */

// 利用者の lib に esnext.disposable がなくても、d.ts の Disposable と Symbol.dispose を解決できるようにする。
/// <reference lib="esnext.disposable" preserve="true" />

// biome-ignore assist/source/organizeImports: @sortStrategy documents-first はドキュメント以外を並べ替えないので、docs はこの export の順に並ぶ
export { SpatialIdSet } from "./spatialIdSet.js";
export { SpatialIdMap, type SpatialIdValue } from "./spatialIdMap.js";
export type { SpatialIdJson } from "./json.js";
