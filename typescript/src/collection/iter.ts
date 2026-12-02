import type { FlexId } from "../spatial-id/flexId.js";
import type { RangeId } from "../spatial-id/rangeId.js";
import type { SingleId } from "../spatial-id/singleId.js";
import { decodeFlexIdAt } from "./raw.js";

/**
 * {@link SpatialIdIter} が返す {@link spatial-id!RangeId} の形。{@link spatial-id!FlexId} と値の組なら、{@link spatial-id!RangeId} と値の組になる。
 */
export type RangeOf<T> = T extends readonly [FlexId, infer V]
  ? [RangeId, V]
  : RangeId;

/**
 * {@link SpatialIdIter} が返す {@link spatial-id!SingleId} の形。{@link spatial-id!FlexId} と値の組なら、{@link spatial-id!SingleId} と値の組になる。
 */
export type SingleOf<T> = T extends readonly [FlexId, infer V]
  ? [SingleId, V]
  : SingleId;

/**
 * コレクションの各メソッドが返す、時空間 ID のイテレーター。
 *
 * 既定では、木が持つ {@link FlexId} を {@link RangeId} に変えて返す。値を持つコレクションでは、{@link RangeId} と値の組を返す。
 * 木が持つ {@link FlexId} のまま受け取るには {@link SpatialIdIter.flexIds}、
 * {@link SingleId} へ展開するには {@link SpatialIdIter.singleIds} を使う。
 *
 * ```ts
 * for (const [id, value] of map.get(area)) {} // RangeId と値
 * for (const [id, value] of map.get(area).flexIds()) {} // FlexId と値
 * for (const [id, value] of map.get(area).singleIds()) {} // SingleId と値
 * ```
 *
 * 取り出す時点で ID を変換する。メソッドを呼んだ時点の中身を持つので、そのあとにコレクションを変えても影響せず、何度でも回せる。
 *
 * @typeParam T 木が持つ要素。集合なら {@link FlexId}、マップなら {@link FlexId} と値の組
 */
export class SpatialIdIter<T extends FlexId | readonly [FlexId, unknown]>
  implements Iterable<RangeOf<T>>
{
  private readonly ids: Float64Array;
  private readonly values: readonly unknown[] | undefined;

  /**
   * @param raw Wasm が返した {@link FlexId} の数値列。マップでは、同じ順に並べた値との組
   *
   * @internal
   */
  constructor(raw: Float64Array | readonly [Float64Array, readonly unknown[]]) {
    [this.ids, this.values] =
      raw instanceof Float64Array ? [raw, undefined] : raw;
  }

  /** 各 {@link FlexId} を `convert` で展開し、値があれば組にして返す。 */
  private *each<U>(
    convert: (id: FlexId) => Iterable<U>,
  ): Generator<U | [U, unknown]> {
    const { ids, values } = this;
    for (let n = 0; n < ids.length / 8; n++) {
      for (const id of convert(decodeFlexIdAt(ids, n))) {
        yield values === undefined ? id : [id, values[n]];
      }
    }
  }

  /** 各要素を {@link RangeId} に変えて返す。 */
  public [Symbol.iterator](): Generator<RangeOf<T>> {
    return this.each((id) => [id.toRangeId()]) as Generator<RangeOf<T>>;
  }

  /** 木が持つ {@link FlexId} のまま返すイテレーターに切り替える。 */
  public flexIds(): Generator<T> {
    return this.each((id) => [id]) as Generator<T>;
  }

  /** 各要素を {@link SingleId} へ展開して返すイテレーターに切り替える。 */
  public singleIds(): Generator<SingleOf<T>> {
    return this.each((id) => id.singleIds()) as Generator<SingleOf<T>>;
  }
}
