import { decodeBase64 } from "../internal/base64.js";
import { FlexId } from "../spatial-id/flexId.js";
import { RangeId } from "../spatial-id/rangeId.js";
import { SingleId } from "../spatial-id/singleId.js";
import type { SpatialId } from "../spatial-id/spatialId.js";
import { TZoomLevel, ZoomLevel } from "../spatial-id/zoomLevel.js";
import type { AllowedIntervals } from "../time/allowedIntervals.js";
import { Interval } from "../time/interval.js";
import {
  initSync,
  HttpSpatialIdMap as SingleHttpMap,
  HttpSpatialIdSet as SingleHttpSet,
  SpatialIdMap as SingleMap,
  Query as SingleQuery,
  SpatialIdSet as SingleSet,
} from "./wasm/gen/spatial_id.js";
import wasmBytes from "./wasm/gen/spatial_id_bg.base64.js";

// dist には wasm/gen/*.d.ts を含めないため、公開側の型宣言が gen/ を参照しないよう構造型で定義する。
export interface RawMap {
  free(): void;
  insert(id: Float64Array, value: unknown): void;
  get(id: Float64Array): [Float64Array, unknown[]];
  remove(id: Float64Array): [Float64Array, unknown[]];
  getOverlapping(id: Float64Array): [Float64Array, unknown[]];
  removeOverlapping(id: Float64Array): [Float64Array, unknown[]];
  spatialFaceNeighbors(id: Float64Array): [Float64Array, unknown[]];
  reconstructedTimeRanges(
    allowedIntervals?: Float64Array,
  ): [Float64Array, unknown[]];
  flatSingleIds(allowedIntervals?: Float64Array): [Float64Array, unknown[]];
  union(other: RawMap): RawMap;
  intersection(other: RawMap): RawMap;
  difference(other: RawMap): RawMap;
  count(): number;
  isEmpty(): boolean;
  clear(): void;
  entries(): [Float64Array, unknown[]];
}

export interface RawSet {
  free(): void;
  insert(id: Float64Array): void;
  get(id: Float64Array): Float64Array;
  remove(id: Float64Array): Float64Array;
  getOverlapping(id: Float64Array): Float64Array;
  removeOverlapping(id: Float64Array): Float64Array;
  spatialFaceNeighbors(id: Float64Array): Float64Array;
  reconstructedTimeRanges(allowedIntervals?: Float64Array): Float64Array;
  flatSingleIds(allowedIntervals?: Float64Array): Float64Array;
  union(other: RawSet): RawSet;
  intersection(other: RawSet): RawSet;
  difference(other: RawSet): RawSet;
  count(): number;
  isEmpty(): boolean;
  clear(): void;
  ids(): Float64Array;
}

export interface RawHttpMap {
  free(): void;
  get(id: Float64Array): Promise<[Float64Array, unknown[]]>;
  getOverlapping(id: Float64Array): Promise<[Float64Array, unknown[]]>;
  reconstructedTimeRanges(
    allowedIntervals?: Float64Array,
  ): Promise<[Float64Array, unknown[]]>;
  flatSingleIds(
    allowedIntervals?: Float64Array,
  ): Promise<[Float64Array, unknown[]]>;
  count(): Promise<number>;
  isEmpty(): boolean;
}

export interface RawHttpSet {
  free(): void;
  get(id: Float64Array): Promise<Float64Array>;
  getOverlapping(id: Float64Array): Promise<Float64Array>;
  reconstructedTimeRanges(
    allowedIntervals?: Float64Array,
  ): Promise<Float64Array>;
  flatSingleIds(allowedIntervals?: Float64Array): Promise<Float64Array>;
  count(): Promise<number>;
  isEmpty(): boolean;
}

export interface RawQuery {
  free(): void;
  pushMap(map: RawMap): void;
  pushSet(set: RawSet): void;
  pushHttpMap(map: RawHttpMap): void;
  pushHttpSet(set: RawHttpSet): void;
  shift(z: number, f: number, x: number, y: number): void;
  zoomOutFxy(z: number, policy: number): void;
  extrude(
    axis: number,
    z: number,
    start: number,
    end: number,
    policy: number,
  ): void;
  falloff(
    axis: number,
    z: number,
    radius: number,
    direction: number | undefined,
    pattern: number,
    policy: number,
  ): void;
  transform(
    kind: number,
    withId: boolean,
    f: (a: never, b: never) => unknown,
  ): void;
  transformExpr(kind: number, expr: string): void;
  merge(policy: number): void;
  binary(kind: number): void;
  validate(): void;
  get(
    targets: Float64Array | undefined,
    overlapping: boolean,
  ): [Float64Array, unknown[]];
  toMap(): RawMap;
  toSet(): RawSet;
  getAsync(
    targets: Float64Array | undefined,
    overlapping: boolean,
    signal: AbortSignal | undefined,
  ): Promise<[Float64Array, unknown[]]>;
  toMapAsync(signal: AbortSignal | undefined): Promise<RawMap>;
  toSetAsync(signal: AbortSignal | undefined): Promise<RawSet>;
}

export interface WasmBackend {
  readonly Query: new () => RawQuery;
  readonly SpatialIdMap: new () => RawMap;
  readonly SpatialIdSet: (new () => RawSet) & { fromMap(map: RawMap): RawSet };
  readonly HttpSpatialIdMap: {
    open(url: string, valueType: string): Promise<RawHttpMap>;
  };
  readonly HttpSpatialIdSet: { open(url: string): Promise<RawHttpSet> };
}

const DEFAULT_MAX_THREADS = 32;

interface ProcessLike {
  versions?: { node?: string };
  getBuiltinModule?: (id: string) => unknown;
}

let mode: "single" | "parallel" | undefined;
let backend: WasmBackend | undefined;
let parallelPromise: Promise<boolean> | undefined;
let parallelPending = false;

function defaultThreads(): number {
  const nav = (globalThis as { navigator?: { hardwareConcurrency?: number } })
    .navigator;
  if (
    typeof nav?.hardwareConcurrency === "number" &&
    nav.hardwareConcurrency >= 1
  ) {
    // 並列アロケーターのシャード数（32）に合わせて既定の上限を設ける。
    return Math.min(Math.floor(nav.hardwareConcurrency), DEFAULT_MAX_THREADS);
  }
  const proc = (globalThis as { process?: ProcessLike }).process;
  const os = proc?.getBuiltinModule?.("node:os") as
    | { availableParallelism?: () => number }
    | undefined;
  const osCores = os?.availableParallelism?.();
  if (typeof osCores === "number" && osCores >= 1) {
    return Math.min(osCores, DEFAULT_MAX_THREADS);
  }
  return 4;
}

function canUseParallel(): boolean {
  if (
    typeof SharedArrayBuffer === "undefined" ||
    typeof Atomics === "undefined"
  ) {
    return false;
  }
  if (
    (globalThis as { crossOriginIsolated?: boolean }).crossOriginIsolated ===
    false
  ) {
    return false;
  }
  const proc = (globalThis as { process?: ProcessLike }).process;
  return proc?.versions !== undefined || typeof Worker !== "undefined";
}

/**
 * 初期化済みの Wasm バックエンドを返す（未初期化なら単一スレッド版を同期で読み込む）。
 */
export function wasm(): WasmBackend {
  if (backend !== undefined) return backend;
  if (parallelPending) {
    throw new Error(
      "enableParallel() is still initializing; await enableParallel() before using collections",
    );
  }
  initSync({ module: decodeBase64(wasmBytes) });
  backend = {
    Query: SingleQuery,
    SpatialIdMap: SingleMap,
    SpatialIdSet: SingleSet,
    HttpSpatialIdMap: SingleHttpMap,
    HttpSpatialIdSet: SingleHttpSet,
  };
  mode = "single";
  return backend;
}

async function initParallel(threads: number): Promise<boolean> {
  if (!canUseParallel()) return false;
  parallelPending = true;
  try {
    const [
      {
        default: init,
        initThreadPool,
        Query,
        SpatialIdMap,
        SpatialIdSet,
        HttpSpatialIdMap,
        HttpSpatialIdSet,
      },
      { default: parallelWasm },
    ] = await Promise.all([
      import("./wasm/gen-parallel/spatial_id.js"),
      import("./wasm/gen-parallel/spatial_id_bg.base64.js"),
    ]);
    await init({ module_or_path: decodeBase64(parallelWasm) });
    await initThreadPool(threads);
    backend = {
      Query,
      SpatialIdMap,
      SpatialIdSet,
      HttpSpatialIdMap,
      HttpSpatialIdSet,
    };
    mode = "parallel";
    return true;
  } catch (err) {
    parallelPromise = undefined;
    throw err;
  } finally {
    parallelPending = false;
  }
}

/**
 * Wasm の並列実行を有効にし、ワーカースレッドプールを準備する。
 *
 * 使う場合は、最初にコレクションや {@link query!Query} を使う前に `await` する。
 * 単一スレッド版がすでに読み込まれている状態で呼ぶと例外を投げる。
 * `SharedArrayBuffer` やワーカーが使えない環境では単一スレッド版のまま `false` を返す。
 * 2回目以降の呼び出しでは初回の結果をそのまま返す。
 *
 * @param threads 使うワーカー数。省くと環境に応じた値（既定の上限 32）を使う。
 * @returns 並列実行が有効になれば `true`、単一スレッドのままなら `false`。
 * @throws `RangeError` `threads` が 1 以上の整数でないとき
 * @throws `Error` すでに単一スレッド版の Wasm が初期化されているとき
 */
export function enableParallel(threads?: number): Promise<boolean> {
  if (threads !== undefined && (!Number.isInteger(threads) || threads < 1)) {
    throw new RangeError(
      `threads must be a positive integer (received ${threads})`,
    );
  }
  if (mode === "single") {
    throw new Error(
      "enableParallel() must be called before creating any SpatialIdMap, SpatialIdSet, or Query",
    );
  }
  if (parallelPromise === undefined) {
    parallelPromise = initParallel(threads ?? defaultThreads());
  }
  return parallelPromise;
}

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

/**
 * Wasm とやりとりする数値列を、1つの ID が占める要素数ごとに区切って `decode` で直す。
 *
 * - {@link RangeId}: `[z, f0, f1, x0, x1, y0, y1, i, t0, t1]`
 * - {@link FlexId}: `[fz, f, xz, x, yz, y, tz, t]`
 * - {@link SingleId}: `[z, f, x, y, i, t]`
 */
function decodeAll<T>(
  values: Float64Array,
  fields: number,
  decode: (at: (k: number) => number) => T,
): T[] {
  const ids = new Array<T>(values.length / fields);
  for (let n = 0; n < ids.length; n++) {
    ids[n] = decode((k) => values[n * fields + k] as number);
  }
  return ids;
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

export function decodeIds(values: Float64Array): RangeId[] {
  return decodeAll(values, 10, (at) =>
    RangeId.createUncheckedWithTime(
      ZoomLevel.createUnchecked(at(0)),
      [at(1), at(2)],
      [at(3), at(4)],
      [at(5), at(6)],
      Interval.create(at(7)),
      [at(8), at(9)],
    ),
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

export function decodeSingleIds(values: Float64Array): SingleId[] {
  return decodeAll(values, 6, (at) =>
    SingleId.createUncheckedWithTime(
      ZoomLevel.createUnchecked(at(0)),
      at(1),
      at(2),
      at(3),
      Interval.create(at(4)),
      at(5),
    ),
  );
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
