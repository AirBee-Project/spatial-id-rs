/**
 * 時空間 ID のコレクションを入力に、演算を組み合わせて変換するクエリ。
 *
 * コレクションの `query()` か {@link Query.from} で作り、演算のメソッドをつなげて組み立てる。
 *
 * ```ts
 * const risk = obstacles
 *   .query()
 *   .falloffX(20, 5, "max")
 *   .merge(weather, "sum")
 *   .toMap();
 * ```
 *
 * HTTP のコレクションを入力に含む Query は {@link ReadAsync} になり、評価に要る範囲だけを取得して Promise で返す。
 *
 * ```ts
 * const remote = await SpatialIdMap.open("https://example.com/risk.sid", "uint32");
 * const risk = await remote.query().merge(local, "sum").get(area);
 * ```
 *
 * @disableGroups
 * @sortStrategy documents-first
 * @module
 */

// biome-ignore assist/source/organizeImports: @sortStrategy documents-first はドキュメント以外を並べ替えないので、docs はこの export の順に並ぶ
export {
  Query,
  type ReadSync,
  type ReadAsync,
  type ReadMode,
  type MergePolicy,
  type FalloffPattern,
} from "./query.js";
