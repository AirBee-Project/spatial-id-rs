import { SpatialIdMap as HttpSpatialIdMap } from "../collection/http/spatialIdMap.js";
import { SpatialIdSet as HttpSpatialIdSet } from "../collection/http/spatialIdSet.js";
import { SpatialIdIter } from "../collection/iter.js";
import {
  SpatialIdMap,
  type SpatialIdValue,
} from "../collection/mem/spatialIdMap.js";
import { SpatialIdSet } from "../collection/mem/spatialIdSet.js";
import {
  decodeFlexIds,
  encodeId,
  type RawQuery,
  wasm,
} from "../collection/raw.js";
import type { FlexId } from "../spatial-id/flexId.js";
import type { SpatialId } from "../spatial-id/spatialId.js";
import { SpatialIdBase } from "../spatial-id/spatialIdBase.js";

/**
 * 同じ場所に複数の値が重なったときに、1つにまとめる規則。
 *
 * - `overwrite`: 後から来た値を採る
 * - `keepExisting`: 先にあった値を採る
 * - `sum`: 和を採る
 * - `max`: 大きい方を採る
 * - `min`: 小さい方を採る
 * - `average`: 平均を採る。整数で割り、端数は切り捨てる
 * - `saturatingSub`: 先にあった値から後から来た値を引く。0 を下回るときは 0 にする
 *
 * `overwrite` と `keepExisting` のほかは、値が数値の {@link Query} でだけ使える。
 */
export type MergePolicy =
  | "overwrite"
  | "keepExisting"
  | "sum"
  | "max"
  | "min"
  | "average"
  | "saturatingSub";

/**
 * 減衰で、距離 `d` に応じて値を減らす割合。半径を `r` とする。
 *
 * - `linear`: `(r - d) / r`。距離に比例して減る
 * - `quadraticIn`: `1 - (d / r)²`。近くではゆっくり、遠くで急に減る
 * - `quadraticOut`: `((r - d) / r)²`。近くで急に、遠くではゆっくり減る
 */
export type FalloffPattern = "linear" | "quadraticIn" | "quadraticOut";

/**
 * 値が数値なら {@link MergePolicy} のすべて、そうでなければ値の型を問わない規則だけを受け付ける。
 *
 * @inline
 */
type PolicyFor<V> = [V] extends [number]
  ? MergePolicy
  : "overwrite" | "keepExisting";

/**
 * 評価する範囲。1つの ID か、ID の並び。省くと全体を評価する。
 *
 * @inline
 */
type Targets = SpatialId | Iterable<SpatialId> | undefined;

const POLICY: Readonly<Record<MergePolicy, number>> = {
  overwrite: 0,
  keepExisting: 1,
  sum: 2,
  max: 3,
  min: 4,
  average: 5,
  saturatingSub: 6,
};

const PATTERN: Readonly<Record<FalloffPattern, number>> = {
  linear: 0,
  quadraticIn: 1,
  quadraticOut: 2,
};

// Wasm の Query が受け取る番号
const AXIS = { f: 0, x: 1, y: 2 } as const;
const TRANSFORM = { filter: 0, map: 1, filterMap: 2 } as const;

type Axis = (typeof AXIS)[keyof typeof AXIS];

/** Wasm の Query に、自身の入力と演算を後置記法で積む。 */
type Emit = (raw: RawQuery) => void;

/**
 * メモリ上のコレクションだけを入力にした {@link Query} の読み方。評価の結果をそのまま返す。
 */
export interface ReadSync {
  /** 読み方を型で区別するためだけにあり、値は持たない。 */
  readonly sync: true;
}

/**
 * HTTP のコレクションを入力に含む {@link Query} の読み方。評価の結果を Promise で返す。
 */
export interface ReadAsync {
  /** 読み方を型で区別するためだけにあり、値は持たない。 */
  readonly async: true;
}

/** {@link Query} の読み方。{@link ReadSync} か {@link ReadAsync}。 */
export type ReadMode = ReadSync | ReadAsync;

/**
 * 2つの読み方を組み合わせた読み方。どちらかが {@link ReadAsync} なら {@link ReadAsync}。
 *
 * @inline
 */
type Join<A extends ReadMode, B extends ReadMode> = [A | B] extends [ReadSync]
  ? ReadSync
  : ReadAsync;

/**
 * 読み方 `M` の Query を評価した結果。{@link ReadAsync} なら Promise で返す。
 *
 * @inline
 */
type Output<M extends ReadMode, T> = M extends ReadAsync ? Promise<T> : T;

/**
 * 値の型を問わない HTTP のマップ。
 *
 * @inline
 */
type AnyHttpMap = HttpSpatialIdMap<number | string | boolean>;

/**
 * 二項演算の相手。{@link Query} か、そのまま {@link Query} の入力にできるコレクション。
 *
 * @inline
 */
type Source<V extends SpatialIdValue> =
  | Query<V, ReadMode>
  | SpatialIdMap<V>
  | HttpSpatialIdMap<Extract<V, number | string | boolean>>;

/**
 * 二項演算の相手 `S` の読み方。
 *
 * @inline
 */
type ModeOf<S> =
  S extends Query<infer _, infer M>
    ? M
    : S extends AnyHttpMap | HttpSpatialIdSet
      ? ReadAsync
      : ReadSync;

/**
 * 評価のオプション。
 *
 * @inline
 */
interface EvaluateOptions {
  /**
   * 評価を中断するシグナル。中断されると `signal.reason` で失敗する。
   * {@link ReadSync} の Query は評価を始める前にだけ確かめる。
   */
  signal?: AbortSignal;
}

function encodeTargets(targets: Targets): Float64Array | undefined {
  if (targets === undefined) return undefined;
  // RangeId などの ID 自身も FlexId の Iterable なので、ID かどうかを先に見る
  const ids = targets instanceof SpatialIdBase ? [targets] : [...targets];
  const out = new Float64Array(ids.length * 10);
  ids.forEach((id, n) => {
    out.set(encodeId(id), n * 10);
  });
  return out;
}

/**
 * {@link SpatialIdSet} や {@link SpatialIdMap} を入力に、演算を組み合わせて変換するクエリ。
 *
 * コレクションの `query()` か {@link Query.from} で作り、演算のメソッドをつなげて組み立てる。
 * 演算のメソッドは新しい {@link Query} を返し、元の {@link Query} は変わらない。
 * {@link Query.get} や {@link Query.toMap} を呼んだときに評価し、入力のコレクションはその時点の中身を使う。
 *
 * ```ts
 * const risk = obstacles
 *   .query()
 *   .falloffX(20, 5, "max")
 *   .merge(weather, "sum")
 *   .toMap();
 * ```
 *
 * 数値の演算（{@link Query.falloffX} など）と、数値の規則（`sum` など）は、値が安全な整数（`Number.isSafeInteger`）の
 * ときだけ使える。評価の途中でそうでない値に出会うと、`TypeError` を投げる。
 * 結果が安全な整数の範囲を超えたときは、`RangeError` を投げる。
 * {@link Query.map} などで {@link SpatialIdValue} 以外の値を返したときも、評価時に `TypeError` を投げる。
 *
 * @typeParam V 値の型。{@link SpatialIdSet} から作ったときは `undefined`
 * @typeParam M 読み方。HTTP のコレクションを入力に含むと {@link ReadAsync} になり、評価の結果を Promise で返す。
 */
export class Query<
  V extends SpatialIdValue = SpatialIdValue,
  M extends ReadMode = ReadSync,
> {
  private readonly emit: Emit;
  /** 型の `M` は実行時には残らないので、評価の仕方を選ぶために持つ。 */
  private readonly async: boolean;
  // 型引数の M を構造に残し、ReadSync と ReadAsync の Query を区別させる
  declare private readonly mode: M;

  private constructor(emit: Emit, async: boolean) {
    this.emit = emit;
    this.async = async;
  }

  /**
   * `source` を入力にした {@link Query} を作る。
   *
   * 評価は {@link Query.get} などを呼んだときに行い、その時点の中身を使う。
   */
  public static from<V extends SpatialIdValue>(
    source: SpatialIdMap<V>,
  ): Query<V, ReadSync>;
  /** 値を持たない集合を入力にした {@link Query} を作る。値はすべて `undefined` になる。 */
  public static from(source: SpatialIdSet): Query<undefined, ReadSync>;
  /** HTTP のマップを入力にした {@link Query} を作る。評価は Promise で返す。 */
  public static from<V extends number | string | boolean>(
    source: HttpSpatialIdMap<V>,
  ): Query<V, ReadAsync>;
  /** HTTP の集合を入力にした {@link Query} を作る。値はすべて `undefined` になり、評価は Promise で返す。 */
  public static from(source: HttpSpatialIdSet): Query<undefined, ReadAsync>;
  public static from(
    source:
      | SpatialIdMap<SpatialIdValue>
      | SpatialIdSet
      | AnyHttpMap
      | HttpSpatialIdSet,
  ): Query<SpatialIdValue, ReadMode> {
    return Query.of(source);
  }

  /** `source` を Wasm の Query に積む。解放済みかは評価するときに確かめるので、Wasm の値は積むときに読む。 */
  private static input(
    source:
      | SpatialIdMap<SpatialIdValue>
      | SpatialIdSet
      | AnyHttpMap
      | HttpSpatialIdSet,
  ): Emit {
    // 公開型に Wasm の値の型を出すと、dist にない Wasm の型定義を .d.ts が参照してしまうので、private のまま読む
    /* biome-ignore-start lint/complexity/useLiteralKeys: private は要素アクセスでしか読めない */
    if (source instanceof SpatialIdSet) {
      return (raw) => raw.pushSet(source["owner"].raw);
    }
    if (source instanceof HttpSpatialIdMap) {
      return (raw) => raw.pushHttpMap(source["owner"].raw);
    }
    if (source instanceof HttpSpatialIdSet) {
      return (raw) => raw.pushHttpSet(source["owner"].raw);
    }
    return (raw) => raw.pushMap(source["owner"].raw);
    /* biome-ignore-end lint/complexity/useLiteralKeys: private は要素アクセスでしか読めない */
  }

  private static of(
    source: Source<SpatialIdValue> | SpatialIdSet | HttpSpatialIdSet,
  ): Query<SpatialIdValue, ReadMode> {
    if (source instanceof Query) return source;
    return new Query(
      Query.input(source),
      source instanceof HttpSpatialIdMap || source instanceof HttpSpatialIdSet,
    );
  }

  private chain<U extends SpatialIdValue>(
    op: (raw: RawQuery) => void,
  ): Query<U, M> {
    return new Query((raw) => {
      this.emit(raw);
      op(raw);
    }, this.async);
  }

  private binary<S>(
    source: Source<SpatialIdValue> | SpatialIdSet | HttpSpatialIdSet,
    op: (raw: RawQuery) => void,
  ): Query<V, Join<M, ModeOf<S>>> {
    const other = Query.of(source);
    return new Query((raw) => {
      this.emit(raw);
      other.emit(raw);
      op(raw);
    }, this.async || other.async);
  }

  /** ズームレベル `z` のインデックスで、F・X・Y 方向へそれぞれ `f`・`x`・`y` 個分だけ平行移動する。 */
  public shiftFxy(z: number, f: number, x: number, y: number): Query<V, M> {
    return this.chain((raw) => raw.shift(z, f, x, y));
  }

  /** ズームレベル `z` のインデックスで、F 方向へ `index` 個分だけ平行移動する。 */
  public shiftF(z: number, index: number): Query<V, M> {
    return this.shiftFxy(z, index, 0, 0);
  }

  /** ズームレベル `z` のインデックスで、X 方向へ `index` 個分だけ平行移動する。 */
  public shiftX(z: number, index: number): Query<V, M> {
    return this.shiftFxy(z, 0, index, 0);
  }

  /** ズームレベル `z` のインデックスで、Y 方向へ `index` 個分だけ平行移動する。 */
  public shiftY(z: number, index: number): Query<V, M> {
    return this.shiftFxy(z, 0, 0, index);
  }

  /**
   * 空間3軸（F・X・Y）をズームレベル `z` まで粗くし、同じ ID にまとまる値を `policy` で1つにする。
   *
   * 値が数値でなければ、`policy` には `overwrite` か `keepExisting` だけを渡せる。
   */
  public zoomOutFxy(z: number, policy: PolicyFor<V>): Query<V, M> {
    return this.chain((raw) => raw.zoomOutFxy(z, POLICY[policy]));
  }

  private extrude(
    axis: Axis,
    z: number,
    start: number,
    end: number,
    policy: MergePolicy,
  ): Query<V, M> {
    return this.chain((raw) =>
      raw.extrude(axis, z, start, end, POLICY[policy]),
    );
  }

  /**
   * ズームレベル `z` の F の範囲 `[start, end]` へ引き延ばし、重なる値を `policy` で1つにする。
   *
   * 値が数値でなければ、`policy` には `overwrite` か `keepExisting` だけを渡せる。
   */
  public extrudeF(
    z: number,
    start: number,
    end: number,
    policy: PolicyFor<V>,
  ): Query<V, M> {
    return this.extrude(AXIS.f, z, start, end, policy);
  }

  /** {@link Query.extrudeF} と同じだが、X 方向へ引き延ばす。 */
  public extrudeX(
    z: number,
    start: number,
    end: number,
    policy: PolicyFor<V>,
  ): Query<V, M> {
    return this.extrude(AXIS.x, z, start, end, policy);
  }

  /** {@link Query.extrudeF} と同じだが、Y 方向へ引き延ばす。 */
  public extrudeY(
    z: number,
    start: number,
    end: number,
    policy: PolicyFor<V>,
  ): Query<V, M> {
    return this.extrude(AXIS.y, z, start, end, policy);
  }

  private falloff(
    axis: Axis,
    z: number,
    radius: number,
    policy: MergePolicy,
    options: FalloffOptions | undefined,
  ): Query<number, M> {
    const direction =
      options?.direction === undefined
        ? undefined
        : options.direction === "upper"
          ? 1
          : 0;
    const pattern = PATTERN[options?.pattern ?? "linear"];
    return this.chain((raw) =>
      raw.falloff(axis, z, radius, direction, pattern, POLICY[policy]),
    );
  }

  /**
   * ズームレベル `z` のインデックスで、F 方向へ値を減らしながら `radius` 個分だけ広げる。広げた値は距離 `radius` で 0 になる。
   * 重なる値は `policy` で1つにする。
   *
   * `options.pattern` で減らし方を選ぶ（既定は `linear`）。
   * `options.direction` に `upper`（座標の大きい側）か `lower`（小さい側）を渡すと、その側にだけ広げる。省くと両側に広げる。
   */
  public falloffF(
    this: Query<number, M>,
    z: number,
    radius: number,
    policy: MergePolicy,
    options?: FalloffOptions,
  ): Query<number, M> {
    return this.falloff(AXIS.f, z, radius, policy, options);
  }

  /** {@link Query.falloffF} と同じだが、X 方向へ広げる。 */
  public falloffX(
    this: Query<number, M>,
    z: number,
    radius: number,
    policy: MergePolicy,
    options?: FalloffOptions,
  ): Query<number, M> {
    return this.falloff(AXIS.x, z, radius, policy, options);
  }

  /** {@link Query.falloffF} と同じだが、Y 方向へ広げる。 */
  public falloffY(
    this: Query<number, M>,
    z: number,
    radius: number,
    policy: MergePolicy,
    options?: FalloffOptions,
  ): Query<number, M> {
    return this.falloff(AXIS.y, z, radius, policy, options);
  }

  private transform<U extends SpatialIdValue>(
    kind: number,
    f: (id: FlexId, value: V) => unknown,
  ): Query<U, M> {
    return this.chain((raw) =>
      raw.transform(kind, true, (id: Float64Array, value: V) =>
        f(decodeFlexIds(id)[0] as FlexId, value),
      ),
    );
  }

  /**
   * 各要素の {@link FlexId} と値を `f` に渡し、`true` を返した要素だけを残す。
   *
   * `f` に渡る {@link FlexId} は、同じ値を持つ領域の断片である。切れ方は中身や評価する範囲によって変わるので、
   * `f` の結果が切れ方に左右されないようにする。値だけを見るなら {@link Query.filterValues} を使う。
   */
  public filter(f: (id: FlexId, value: V) => boolean): Query<V, M> {
    return this.transform(TRANSFORM.filter, f);
  }

  /** 各要素の {@link FlexId} と値を `f` で写す。{@link FlexId} の扱いは {@link Query.filter} と同じ。 */
  public map<U extends SpatialIdValue>(
    f: (id: FlexId, value: V) => U,
  ): Query<U, M> {
    return this.transform(TRANSFORM.map, f);
  }

  /**
   * 各要素の {@link FlexId} と値を `f` で写し、`undefined` を返した要素を取り除く。
   * {@link FlexId} の扱いは {@link Query.filter} と同じ。
   */
  public filterMap<U extends SpatialIdValue>(
    f: (id: FlexId, value: V) => U | undefined,
  ): Query<U, M> {
    return this.transform(TRANSFORM.filterMap, f);
  }

  /** 各値を `f` に渡し、`true` を返した要素だけを残す。 */
  public filterValues(f: (value: V) => boolean): Query<V, M> {
    return this.chain((raw) => raw.transform(TRANSFORM.filter, false, f));
  }

  /** 各値を `f` で写す。 */
  public mapValues<U extends SpatialIdValue>(f: (value: V) => U): Query<U, M> {
    return this.chain((raw) => raw.transform(TRANSFORM.map, false, f));
  }

  /** 各値を `f` で写し、`undefined` を返した要素を取り除く。 */
  public filterMapValues<U extends SpatialIdValue>(
    f: (value: V) => U | undefined,
  ): Query<U, M> {
    return this.chain((raw) => raw.transform(TRANSFORM.filterMap, false, f));
  }

  /** 各値を変数 `value` に束縛して CEL 式 `expr` を評価し、`true` を返した要素だけを残す。 */
  public filterValuesExpr(expr: string): Query<V, M> {
    return this.chain((raw) => raw.transformExpr(TRANSFORM.filter, expr));
  }

  /** 各値を変数 `value` に束縛して CEL 式 `expr` を評価し、結果を写す。 */
  public mapValuesExpr<U extends SpatialIdValue = SpatialIdValue>(
    expr: string,
  ): Query<U, M> {
    return this.chain((raw) => raw.transformExpr(TRANSFORM.map, expr));
  }

  /** 各値を変数 `value` に束縛して CEL 式 `expr` を評価し、`null` を返した要素を取り除く。 */
  public filterMapValuesExpr<U extends SpatialIdValue = SpatialIdValue>(
    expr: string,
  ): Query<U, M> {
    return this.chain((raw) => raw.transformExpr(TRANSFORM.filterMap, expr));
  }

  /**
   * `other` と重ね合わせ、重なる部分の値を `policy` で1つにする。片側にしかない部分はそのまま残す。
   *
   * 値が数値でなければ、`policy` には `overwrite` か `keepExisting` だけを渡せる。
   * どちらかが {@link ReadAsync} なら、結果も {@link ReadAsync} になる。
   */
  public merge<S extends Source<V>>(
    other: S,
    policy: PolicyFor<V>,
  ): Query<V, Join<M, ModeOf<S>>> {
    return this.binary<S>(other, (raw) => raw.merge(POLICY[policy]));
  }

  /** `other` と重なる部分だけを、このクエリの値で残す。`other` の値の型は問わない。読み方は {@link Query.merge} と同じく決まる。 */
  public intersection<
    S extends Source<SpatialIdValue> | SpatialIdSet | HttpSpatialIdSet,
  >(other: S): Query<V, Join<M, ModeOf<S>>> {
    return this.binary<S>(other, (raw) => raw.binary(0));
  }

  /** `other` と重なる部分を取り除く。`other` の値の型は問わない。読み方は {@link Query.merge} と同じく決まる。 */
  public difference<
    S extends Source<SpatialIdValue> | SpatialIdSet | HttpSpatialIdSet,
  >(other: S): Query<V, Join<M, ModeOf<S>>> {
    return this.binary<S>(other, (raw) => raw.binary(1));
  }

  /** Wasm の Query を作って演算を積む。積む途中で失敗したら、作った Query を解放してから投げる。 */
  private build(): RawQuery {
    const raw = new (wasm().Query)();
    try {
      this.emit(raw);
    } catch (e) {
      raw.free();
      throw e;
    }
    return raw;
  }

  /**
   * 読み方に合わせて評価する。{@link ReadAsync} では、積む途中の失敗も Promise の失敗にする。
   *
   * Wasm の Query は評価すると解放されるので、評価のたびに作り直す。
   */
  private evaluate<T>(
    options: EvaluateOptions | undefined,
    sync: (raw: RawQuery) => T,
    async: (raw: RawQuery, signal: AbortSignal | undefined) => Promise<T>,
  ): Output<M, T> {
    if (this.async) {
      const signal = options?.signal;
      return Promise.resolve().then(() =>
        async(this.build(), signal),
      ) as Output<M, T>;
    }
    options?.signal?.throwIfAborted();
    return sync(this.build()) as Output<M, T>;
  }

  /** 演算のパラメーターがすべて正しいかを確かめる。正しくなければ例外を投げる。読み方によらず、入力は読まない。 */
  public validate(): void {
    this.build().validate();
  }

  /**
   * 評価し、`targets` の中にある部分を値と組にして返す。`targets` を省くと全体を返す。
   *
   * 結果は {@link collection!SpatialIdIter} で返す。{@link spatial-id!FlexId} や {@link spatial-id!SingleId} で受け取るには、
   * {@link collection!SpatialIdIter.flexIds} や {@link collection!SpatialIdIter.singleIds} を使う。
   * {@link ReadAsync} の Query は、評価に要る範囲だけを入力から取得し、Promise で返す。
   */
  public get(
    targets?: SpatialId | Iterable<SpatialId>,
    options?: EvaluateOptions,
  ): Output<M, SpatialIdIter<[FlexId, V]>> {
    return this.evaluate(
      options,
      (raw) => new SpatialIdIter(raw.get(encodeTargets(targets), false)),
      async (raw, signal) =>
        new SpatialIdIter(
          await raw.getAsync(encodeTargets(targets), false, signal),
        ),
    );
  }

  /**
   * {@link Query.get} と同じく評価するが、返す要素を `targets` で切り取らない。
   * `targets` からはみ出した、より大きな ID が返ることがある。
   */
  public getOverlapping(
    targets?: SpatialId | Iterable<SpatialId>,
    options?: EvaluateOptions,
  ): Output<M, SpatialIdIter<[FlexId, V]>> {
    return this.evaluate(
      options,
      (raw) => new SpatialIdIter(raw.get(encodeTargets(targets), true)),
      async (raw, signal) =>
        new SpatialIdIter(
          await raw.getAsync(encodeTargets(targets), true, signal),
        ),
    );
  }

  /** 全体を評価し、結果を {@link SpatialIdMap} にして返す。 */
  public toMap(options?: EvaluateOptions): Output<M, SpatialIdMap<V>> {
    /* biome-ignore-start lint/complexity/useLiteralKeys: private は要素アクセスでしか読めない */
    return this.evaluate(
      options,
      (raw) => SpatialIdMap["wrap"]<V>(raw.toMap()),
      async (raw, signal) =>
        SpatialIdMap["wrap"]<V>(await raw.toMapAsync(signal)),
    );
    /* biome-ignore-end lint/complexity/useLiteralKeys: private は要素アクセスでしか読めない */
  }

  /** 全体を評価し、結果を値を持たない {@link SpatialIdSet} にして返す。 */
  public toSet(options?: EvaluateOptions): Output<M, SpatialIdSet> {
    /* biome-ignore-start lint/complexity/useLiteralKeys: private は要素アクセスでしか読めない */
    return this.evaluate(
      options,
      (raw) => SpatialIdSet["wrap"](raw.toSet()),
      async (raw, signal) => SpatialIdSet["wrap"](await raw.toSetAsync(signal)),
    );
    /* biome-ignore-end lint/complexity/useLiteralKeys: private は要素アクセスでしか読めない */
  }
}

// collection から query を import すると依存が循環し、collection だけを使うバンドルにも Query が入るので、
// query() は query の側から各クラスへ足す。query を読み込んだときだけ使える。
declare module "../collection/mem/spatialIdMap.js" {
  interface SpatialIdMap<V extends SpatialIdValue> {
    /** このマップを入力にした {@link Query} を作る。{@link Query.from} と同じ。 */
    query(): Query<V, ReadSync>;
  }
}

declare module "../collection/mem/spatialIdSet.js" {
  interface SpatialIdSet {
    /** この集合を入力にした {@link Query} を作る。{@link Query.from} と同じ。 */
    query(): Query<undefined, ReadSync>;
  }
}

declare module "../collection/http/spatialIdMap.js" {
  interface SpatialIdMap<V extends number | string | boolean> {
    /** このマップを入力にした {@link Query} を作る。{@link Query.from} と同じ。 */
    query(): Query<V, ReadAsync>;
  }
}

declare module "../collection/http/spatialIdSet.js" {
  interface SpatialIdSet {
    /** この集合を入力にした {@link Query} を作る。{@link Query.from} と同じ。 */
    query(): Query<undefined, ReadAsync>;
  }
}

SpatialIdMap.prototype.query = function <V extends SpatialIdValue>(
  this: SpatialIdMap<V>,
) {
  return Query.from(this);
};
SpatialIdSet.prototype.query = function (this: SpatialIdSet) {
  return Query.from(this);
};
HttpSpatialIdMap.prototype.query = function <
  V extends number | string | boolean,
>(this: HttpSpatialIdMap<V>) {
  return Query.from(this);
};
HttpSpatialIdSet.prototype.query = function (this: HttpSpatialIdSet) {
  return Query.from(this);
};

/**
 * 減衰の演算のオプション。
 *
 * @inline
 */
interface FalloffOptions {
  /** 値の減らし方。既定は `linear`。 */
  pattern?: FalloffPattern;
  /** 広げる向き。`upper` は座標の大きい側、`lower` は小さい側。省くと両側に広げる。 */
  direction?: "upper" | "lower";
}
