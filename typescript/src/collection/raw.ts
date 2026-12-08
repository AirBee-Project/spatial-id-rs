import { FlexId } from "../spatial-id/flexId.js";
import type { SpatialId } from "../spatial-id/spatialId.js";
import { TZoomLevel, ZoomLevel } from "../spatial-id/zoomLevel.js";
import type { AllowedIntervals } from "../time/allowedIntervals.js";
import { decodeAll } from "../wasm/runtime.js";

export {
  decodeIds,
  decodeSingleIds,
  type RawHttpMap,
  type RawHttpSet,
  type RawMap,
  type RawQuery,
  type RawSet,
  wasm,
} from "../wasm/runtime.js";

/** Wasm の値を持ち、その解放を受け持つ。 */
export class RawOwner<R extends { free(): void }> {
  private current: R | undefined;

  constructor(raw: R) {
    this.current = raw;
  }

  /** 解放済みの値を Wasm に渡すと、受け取った側の借用が戻らずに使えなくなるので、渡す前に例外を投げる。 */
  public get raw(): R {
    if (this.current === undefined) {
      throw new Error("the collection has already been disposed");
    }
    return this.current;
  }

  public dispose(): void {
    const raw = this.current;
    this.current = undefined;
    raw?.free();
  }
}

export function encodeId(id: SpatialId): Float64Array {
  const r = id.toRangeId();
  return Float64Array.of(
    r.z,
    r.f[0],
    r.f[1],
    r.x[0],
    r.x[1],
    r.y[0],
    r.y[1],
    r.i.seconds(),
    r.t[0],
    r.t[1],
  );
}

function flexIdFrom(at: (k: number) => number): FlexId {
  return FlexId.createUncheckedWithTime(
    ZoomLevel.createUnchecked(at(0)),
    at(1),
    ZoomLevel.createUnchecked(at(2)),
    at(3),
    ZoomLevel.createUnchecked(at(4)),
    at(5),
    TZoomLevel.createUnchecked(at(6)),
    at(7),
  );
}

export function decodeFlexIds(values: Float64Array): FlexId[] {
  return decodeAll(values, 8, flexIdFrom);
}

/** `values` の `n` 番目の {@link FlexId} だけを直す。全体を直さずに、取り出すときに1つずつ直すために使う。 */
export function decodeFlexIdAt(values: Float64Array, n: number): FlexId {
  return flexIdFrom((k) => values[n * 8 + k] as number);
}

/** {@link AllowedIntervals} は候補の秒数の列で渡し、省略は `undefined` のまま渡す。 */
export function encodeIntervals(
  intervals: AllowedIntervals | undefined,
): Float64Array | undefined {
  return intervals && Float64Array.from(intervals, (i) => i.seconds());
}

/** Wasm が返す `[ID の数値列, 値の配列]` を、`decode` で直した ID と値の組にする。 */
export function decodeEntries<I, V>(
  [ids, values]: [Float64Array, unknown[]],
  decode: (values: Float64Array) => I[],
): [I, V][] {
  // Wasm は値の型を知らないので、挿入したときの `V` に戻す
  return decode(ids).map((id, n) => [id, values[n] as V]);
}

/** Wasm 側は相対 URL を解決できないので、ブラウザではページの URL を基準に絶対 URL にしてから渡す。 */
export function resolveUrl(url: string | URL): string {
  const base = (globalThis as { location?: { href: string } }).location?.href;
  return new URL(url, base).href;
}
