/* tslint:disable */
/* eslint-disable */

/**
 * 値は開くときに指定した型で読み、JS のプリミティブで返す。
 */
export class HttpSpatialIdMap {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    count(): Promise<number>;
    flatSingleIds(allowed_intervals?: Float64Array | number[] | null): Promise<[Float64Array, unknown[]]>;
    getOverlapping(id: Float64Array | number[]): Promise<[Float64Array, unknown[]]>;
    get(id: Float64Array | number[]): Promise<[Float64Array, unknown[]]>;
    isEmpty(): boolean;
    /**
     * `valueType` はファイルに記録した値の型名（`uint8`〜`uint64`、`int8`〜`int64`、`boolean`、`string`）。
     */
    static open(url: string, value_type: string): Promise<HttpSpatialIdMap>;
    reconstructedTimeRanges(allowed_intervals?: Float64Array | number[] | null): Promise<[Float64Array, unknown[]]>;
}

export class HttpSpatialIdSet {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    count(): Promise<number>;
    flatSingleIds(allowed_intervals?: Float64Array | number[] | null): Promise<Float64Array>;
    getOverlapping(id: Float64Array | number[]): Promise<Float64Array>;
    get(id: Float64Array | number[]): Promise<Float64Array>;
    isEmpty(): boolean;
    static open(url: string): Promise<HttpSpatialIdSet>;
    reconstructedTimeRanges(allowed_intervals?: Float64Array | number[] | null): Promise<Float64Array>;
}

export class Query {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * `kind` は 0 が intersection、1 が difference。左側の値を残すので、右側の値は左側の型の値に置き換えてから重ねる。
     */
    binary(kind: number): void;
    /**
     * `axis` は 0 が F、1 が X、2 が Y。
     */
    extrude(axis: number, z: number, start: number, end: number, policy: number): void;
    /**
     * `axis` は 0 が F、1 が X、2 が Y。`direction` は 0 が座標の小さい側、1 が大きい側で、省くと両側。
     */
    falloff(axis: number, z: number, radius: number, direction: number | null | undefined, pattern: number, policy: number): void;
    /**
     * [`get`](Self::get) と同じだが、どちらの読み方の Query も評価できる。
     *
     * 非同期の評価は RangeId で返すので、同じ領域を表す FlexId に直して返す。
     *
     * `signal` が中断されると、`signal.reason` で reject する。
     */
    getAsync(targets: Float64Array | number[] | null | undefined, overlapping: boolean, signal?: AbortSignal | null): Promise<[Float64Array, unknown[]]>;
    /**
     * `targets` の中にある部分を `[FlexId の数値列, 値の配列]` で返す。`targets` を省くと全体を返す。
     *
     * `overlapping` のとき `targets` で切り取らない。
     */
    get(targets: Float64Array | number[] | null | undefined, overlapping: boolean): [Float64Array, unknown[]];
    /**
     * 積んだ2つを `policy` で重ね合わせる。
     */
    merge(policy: number): void;
    constructor();
    pushHttpMap(map: HttpSpatialIdMap): void;
    pushHttpSet(set: HttpSpatialIdSet): void;
    pushMap(map: SpatialIdMap): void;
    pushSet(set: SpatialIdSet): void;
    shift(z: number, f: number, x: number, y: number): void;
    toMapAsync(signal?: AbortSignal | null): Promise<SpatialIdMap>;
    toMap(): SpatialIdMap;
    toSetAsync(signal?: AbortSignal | null): Promise<SpatialIdSet>;
    toSet(): SpatialIdSet;
    /**
     * `kind` は 0 が filter、1 が map、2 が filterMap。filterMap は `null` を返した要素を取り除く。
     */
    transformExpr(kind: number, expr: string): void;
    /**
     * `kind` は 0 が filter、1 が map、2 が filterMap。filterMap は `undefined` を返した要素を取り除く。
     *
     * `withId` のとき `f` は `(flexId, value)`、そうでなければ `(value)` を受け取る。
     * `flexId` は `[fz, f, xz, x, yz, y, tz, t]` の数値列。
     */
    transform(kind: number, with_id: boolean, f: Function): void;
    validate(): void;
    zoomOutFxy(z: number, policy: number): void;
}

/**
 * 値は JS のプリミティブ（`number | string | boolean | null | undefined`）を保持し、JS の `===` で比べる。
 */
export class SpatialIdMap {
    free(): void;
    [Symbol.dispose](): void;
    clear(): void;
    count(): number;
    difference(other: SpatialIdMap): SpatialIdMap;
    entries(): [Float64Array, unknown[]];
    flatSingleIds(allowed_intervals?: Float64Array | number[] | null): [Float64Array, unknown[]];
    getOverlapping(id: Float64Array | number[]): [Float64Array, unknown[]];
    /**
     * 取得系は `[FlexId の数値列, 値の配列]` を返す。`RangeId` と `SingleId` への変換は TS 側で行う。
     */
    get(id: Float64Array | number[]): [Float64Array, unknown[]];
    insert(id: Float64Array | number[], value: unknown): void;
    intersection(other: SpatialIdMap): SpatialIdMap;
    isEmpty(): boolean;
    constructor();
    reconstructedTimeRanges(allowed_intervals?: Float64Array | number[] | null): [Float64Array, unknown[]];
    removeOverlapping(id: Float64Array | number[]): [Float64Array, unknown[]];
    remove(id: Float64Array | number[]): [Float64Array, unknown[]];
    spatialFaceNeighbors(id: Float64Array | number[]): [Float64Array, unknown[]];
    union(other: SpatialIdMap): SpatialIdMap;
}

export class SpatialIdSet {
    free(): void;
    [Symbol.dispose](): void;
    clear(): void;
    count(): number;
    difference(other: SpatialIdSet): SpatialIdSet;
    flatSingleIds(allowed_intervals?: Float64Array | number[] | null): Float64Array;
    static fromMap(map: SpatialIdMap): SpatialIdSet;
    getOverlapping(id: Float64Array | number[]): Float64Array;
    /**
     * 取得系は FlexId の数値列を返す。`RangeId` と `SingleId` への変換は TS 側で行う。
     */
    get(id: Float64Array | number[]): Float64Array;
    ids(): Float64Array;
    insert(id: Float64Array | number[]): void;
    intersection(other: SpatialIdSet): SpatialIdSet;
    isEmpty(): boolean;
    constructor();
    reconstructedTimeRanges(allowed_intervals?: Float64Array | number[] | null): Float64Array;
    removeOverlapping(id: Float64Array | number[]): Float64Array;
    remove(id: Float64Array | number[]): Float64Array;
    spatialFaceNeighbors(id: Float64Array | number[]): Float64Array;
    union(other: SpatialIdSet): SpatialIdSet;
}

export function initThreadPool(num_threads: number): Promise<any>;

/**
 * `panic = "abort"` では panic が位置もメッセージもない `unreachable` になるので、abort の前に Console へ出す
 */
export function start(): void;

export class wbg_rayon_PoolBuilder {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    build(): void;
    numThreads(): number;
    receiver(): number;
}

export function wbg_rayon_start_worker(receiver: number): void;

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
    readonly __wbg_httpspatialidmap_free: (a: number, b: number) => void;
    readonly __wbg_httpspatialidset_free: (a: number, b: number) => void;
    readonly __wbg_query_free: (a: number, b: number) => void;
    readonly __wbg_spatialidmap_free: (a: number, b: number) => void;
    readonly __wbg_spatialidset_free: (a: number, b: number) => void;
    readonly __wbg_wbg_rayon_poolbuilder_free: (a: number, b: number) => void;
    readonly httpspatialidmap_count: (a: number) => any;
    readonly httpspatialidmap_flatSingleIds: (a: number, b: number, c: number) => [number, number, number];
    readonly httpspatialidmap_get: (a: number, b: number, c: number) => [number, number, number];
    readonly httpspatialidmap_getOverlapping: (a: number, b: number, c: number) => [number, number, number];
    readonly httpspatialidmap_isEmpty: (a: number) => number;
    readonly httpspatialidmap_open: (a: number, b: number, c: number, d: number) => any;
    readonly httpspatialidmap_reconstructedTimeRanges: (a: number, b: number, c: number) => [number, number, number];
    readonly httpspatialidset_count: (a: number) => any;
    readonly httpspatialidset_flatSingleIds: (a: number, b: number, c: number) => [number, number, number];
    readonly httpspatialidset_get: (a: number, b: number, c: number) => [number, number, number];
    readonly httpspatialidset_getOverlapping: (a: number, b: number, c: number) => [number, number, number];
    readonly httpspatialidset_isEmpty: (a: number) => number;
    readonly httpspatialidset_open: (a: number, b: number) => any;
    readonly httpspatialidset_reconstructedTimeRanges: (a: number, b: number, c: number) => [number, number, number];
    readonly initThreadPool: (a: number) => any;
    readonly query_binary: (a: number, b: number) => [number, number];
    readonly query_extrude: (a: number, b: number, c: number, d: number, e: number, f: number) => [number, number];
    readonly query_falloff: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => [number, number];
    readonly query_get: (a: number, b: number, c: number, d: number) => [number, number, number];
    readonly query_getAsync: (a: number, b: number, c: number, d: number, e: number) => any;
    readonly query_merge: (a: number, b: number) => [number, number];
    readonly query_new: () => number;
    readonly query_pushHttpMap: (a: number, b: number) => void;
    readonly query_pushHttpSet: (a: number, b: number) => void;
    readonly query_pushMap: (a: number, b: number) => void;
    readonly query_pushSet: (a: number, b: number) => void;
    readonly query_shift: (a: number, b: number, c: number, d: number, e: number) => [number, number];
    readonly query_toMap: (a: number) => [number, number, number];
    readonly query_toMapAsync: (a: number, b: number) => any;
    readonly query_toSet: (a: number) => [number, number, number];
    readonly query_toSetAsync: (a: number, b: number) => any;
    readonly query_transform: (a: number, b: number, c: number, d: any) => [number, number];
    readonly query_transformExpr: (a: number, b: number, c: number, d: number) => [number, number];
    readonly query_validate: (a: number) => [number, number];
    readonly query_zoomOutFxy: (a: number, b: number, c: number) => [number, number];
    readonly spatialidmap_clear: (a: number) => void;
    readonly spatialidmap_count: (a: number) => number;
    readonly spatialidmap_difference: (a: number, b: number) => number;
    readonly spatialidmap_entries: (a: number) => any;
    readonly spatialidmap_flatSingleIds: (a: number, b: number, c: number) => [number, number, number];
    readonly spatialidmap_get: (a: number, b: number, c: number) => [number, number, number];
    readonly spatialidmap_getOverlapping: (a: number, b: number, c: number) => [number, number, number];
    readonly spatialidmap_insert: (a: number, b: number, c: number, d: any) => [number, number];
    readonly spatialidmap_intersection: (a: number, b: number) => number;
    readonly spatialidmap_isEmpty: (a: number) => number;
    readonly spatialidmap_new: () => number;
    readonly spatialidmap_reconstructedTimeRanges: (a: number, b: number, c: number) => [number, number, number];
    readonly spatialidmap_remove: (a: number, b: number, c: number) => [number, number, number];
    readonly spatialidmap_removeOverlapping: (a: number, b: number, c: number) => [number, number, number];
    readonly spatialidmap_spatialFaceNeighbors: (a: number, b: number, c: number) => [number, number, number];
    readonly spatialidmap_union: (a: number, b: number) => number;
    readonly spatialidset_clear: (a: number) => void;
    readonly spatialidset_count: (a: number) => number;
    readonly spatialidset_difference: (a: number, b: number) => number;
    readonly spatialidset_flatSingleIds: (a: number, b: number, c: number) => [number, number, number, number];
    readonly spatialidset_fromMap: (a: number) => number;
    readonly spatialidset_get: (a: number, b: number, c: number) => [number, number, number, number];
    readonly spatialidset_getOverlapping: (a: number, b: number, c: number) => [number, number, number, number];
    readonly spatialidset_ids: (a: number) => [number, number];
    readonly spatialidset_insert: (a: number, b: number, c: number) => [number, number];
    readonly spatialidset_intersection: (a: number, b: number) => number;
    readonly spatialidset_isEmpty: (a: number) => number;
    readonly spatialidset_new: () => number;
    readonly spatialidset_reconstructedTimeRanges: (a: number, b: number, c: number) => [number, number, number, number];
    readonly spatialidset_remove: (a: number, b: number, c: number) => [number, number, number, number];
    readonly spatialidset_removeOverlapping: (a: number, b: number, c: number) => [number, number, number, number];
    readonly spatialidset_spatialFaceNeighbors: (a: number, b: number, c: number) => [number, number, number, number];
    readonly spatialidset_union: (a: number, b: number) => number;
    readonly start: () => void;
    readonly wbg_rayon_poolbuilder_build: (a: number) => void;
    readonly wbg_rayon_poolbuilder_numThreads: (a: number) => number;
    readonly wbg_rayon_poolbuilder_receiver: (a: number) => number;
    readonly wbg_rayon_start_worker: (a: number) => void;
    readonly wasm_bindgen_ded49d932420c94b___convert__closures_____invoke___js_sys_b99f72afb83e93d6___Function_fn_wasm_bindgen_ded49d932420c94b___JsValue_____wasm_bindgen_ded49d932420c94b___sys__Undefined___js_sys_b99f72afb83e93d6___Function_fn_wasm_bindgen_ded49d932420c94b___JsValue_____wasm_bindgen_ded49d932420c94b___sys__Undefined_______true_: (a: number, b: number, c: any, d: any) => void;
    readonly wasm_bindgen_ded49d932420c94b___convert__closures_____invoke___wasm_bindgen_ded49d932420c94b___JsValue__core_761fbcb20dbe0091___result__Result_____wasm_bindgen_ded49d932420c94b___JsError___true_: (a: number, b: number, c: any) => [number, number];
    readonly wasm_bindgen_ded49d932420c94b___convert__closures_____invoke___wasm_bindgen_ded49d932420c94b___JsValue______true_: (a: number, b: number, c: any) => void;
    readonly wasm_bindgen_ded49d932420c94b___convert__closures_____invoke_______true_: (a: number, b: number) => void;
    readonly memory: WebAssembly.Memory;
    readonly __wbindgen_malloc: (a: number, b: number) => number;
    readonly __wbindgen_realloc: (a: number, b: number, c: number, d: number) => number;
    readonly __wbindgen_free: (a: number, b: number, c: number) => void;
    readonly __wbindgen_exn_store: (a: number) => void;
    readonly __externref_table_alloc: () => number;
    readonly __wbindgen_externrefs: WebAssembly.Table;
    readonly __wbindgen_destroy_closure: (a: number, b: number) => void;
    readonly __externref_table_dealloc: (a: number) => void;
    readonly __wbindgen_thread_destroy: (a?: number, b?: number, c?: number) => void;
    readonly __wbindgen_start: (a: number) => void;
}

export type SyncInitInput = BufferSource | WebAssembly.Module;

/**
 * Instantiates the given `module`, which can either be bytes or
 * a precompiled `WebAssembly.Module`.
 *
 * @param {{ module: SyncInitInput, memory?: WebAssembly.Memory, thread_stack_size?: number }} module - Passing `SyncInitInput` directly is deprecated.
 * @param {WebAssembly.Memory} memory - Deprecated.
 *
 * @returns {InitOutput}
 */
export function initSync(module: { module: SyncInitInput, memory?: WebAssembly.Memory, thread_stack_size?: number } | SyncInitInput, memory?: WebAssembly.Memory): InitOutput;

/**
 * If `module_or_path` is {RequestInfo} or {URL}, makes a request and
 * for everything else, calls `WebAssembly.instantiate` directly.
 *
 * @param {{ module_or_path: InitInput | Promise<InitInput>, memory?: WebAssembly.Memory, thread_stack_size?: number }} module_or_path - Passing `InitInput` directly is deprecated.
 * @param {WebAssembly.Memory} memory - Deprecated.
 *
 * @returns {Promise<InitOutput>}
 */
export default function __wbg_init (module_or_path: { module_or_path: InitInput | Promise<InitInput>, memory?: WebAssembly.Memory, thread_stack_size?: number } | InitInput | Promise<InitInput>, memory?: WebAssembly.Memory): Promise<InitOutput>;
