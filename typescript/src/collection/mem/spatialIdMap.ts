import type { FlexId } from "../../spatial-id/flexId.js";
import type { RangeId } from "../../spatial-id/rangeId.js";
import type { SingleId } from "../../spatial-id/singleId.js";
import type { SpatialId } from "../../spatial-id/spatialId.js";
import { AllowedIntervals } from "../../time/allowedIntervals.js";
import { SpatialIdIter } from "../iter.js";
import {
  decodeEntries,
  decodeIds,
  decodeSingleIds,
  encodeId,
  encodeIntervals,
  type RawMap,
  RawOwner,
  wasm,
} from "../raw.js";
import {
  decodeJsonMap,
  encodeJsonDocument,
  encodeJsonEntry,
  type SpatialIdJson,
} from "./json.js";
import type { SpatialIdSet } from "./spatialIdSet.js";

/**
 * {@link SpatialIdMap} と {@link query!Query} の値として持てる型。
 *
 * Rust 版の DiskValue のうち、JS のプリミティブで表せるものに限る。
 * `number` は安全な整数（`Number.isSafeInteger`）だけを持て、`undefined` は Rust の `()` にあたる。
 */
export type SpatialIdValue = number | string | boolean | undefined;

/**
 * 時空間 ID の場所ごとに値を持つマップ。
 *
 * 値には {@link SpatialIdValue}（安全な整数の `number`・`string`・`boolean`・`undefined`）を入れられる。
 * 値は `===` で比べ、同じ値を持つ隣り合った場所は1つにまとめて持つ。
 */
export class SpatialIdMap<V extends SpatialIdValue = SpatialIdValue>
  implements Iterable<[RangeId, V]>, Disposable
{
  private owner: RawOwner<RawMap>;

  /**
   * 空のマップを作る。`entries` を渡すと、先頭から順に挿入したマップを作る。
   *
   * @throws `TypeError` 値に {@link SpatialIdValue} 以外が含まれるとき
   */
  constructor(entries?: Iterable<readonly [SpatialId, V]>) {
    this.owner = new RawOwner(new (wasm().SpatialIdMap)());
    if (entries !== undefined) {
      for (const [id, value] of entries) this.insert(id, value);
    }
  }

  // geometry と spatial-id の型は `create` で作り、コンストラクターを公開していない。
  // それにそろえて `create` を用意しつつ、JS の Map と同じ `new` でも作れるようコンストラクターも公開している。
  /** {@link SpatialIdMap} を作る。`new SpatialIdMap(entries)` と同じ。 */
  public static create<V extends SpatialIdValue>(
    entries?: Iterable<readonly [SpatialId, V]>,
  ): SpatialIdMap<V> {
    return new SpatialIdMap(entries);
  }

  /** `set` の各場所に `undefined` を入れたマップを作る。`set` は変わらない。 */
  public static from(set: SpatialIdSet): SpatialIdMap<undefined> {
    // 公開型に RawSet を出すと、dist にない Wasm の型定義を .d.ts が参照してしまうので、private のまま読む
    // biome-ignore lint/complexity/useLiteralKeys: private は要素アクセスでしか読めない
    return SpatialIdMap.wrap(wasm().SpatialIdMap.fromSet(set["owner"].raw));
  }

  /**
   * {@link SpatialIdJson} からマップを作る。`data` はちょうど1件で、各 ID は `ref` で値を指さなければならない。
   *
   * ```ts
   * const map = SpatialIdMap.fromJSON<number>(JSON.parse(text));
   * ```
   *
   * @throws {@link spatial-id!SpatialIdError} ID の値が範囲外のとき
   * @throws `TypeError` スキーマに沿っていないか、値に {@link SpatialIdValue} 以外が含まれるとき
   */
  public static fromJSON<V extends SpatialIdValue>(
    json: SpatialIdJson<V>,
  ): SpatialIdMap<V> {
    return new SpatialIdMap(decodeJsonMap<V>(json));
  }

  private static wrap<V extends SpatialIdValue>(raw: RawMap): SpatialIdMap<V> {
    // コンストラクターを通すと空の RawMap を余分に作るので、通さずに作る
    const wrapped: SpatialIdMap<V> = Object.create(SpatialIdMap.prototype);
    wrapped.owner = new RawOwner(raw);
    return wrapped;
  }

  /**
   * `id` が占める場所に `value` を入れる。すでに値がある場所は上書きする。
   *
   * @throws `TypeError` `value` が {@link SpatialIdValue} でないとき
   */
  public insert(id: SpatialId, value: V): void {
    this.owner.raw.insert(encodeId(id), value);
  }

  /** `id` と重なる部分を `id` で切り取り、値と組にして返す。 */
  public get(id: SpatialId): SpatialIdIter<[FlexId, V]> {
    return new SpatialIdIter(this.owner.raw.get(encodeId(id)));
  }

  /** `id` と重なる部分を取り除き、取り除いた部分を値と組にして返す。 */
  public remove(id: SpatialId): SpatialIdIter<[FlexId, V]> {
    return new SpatialIdIter(this.owner.raw.remove(encodeId(id)));
  }

  /** {@link SpatialIdMap.get} と異なり切り取らず、`id` と重なる ID をそのまま値と組にして返す。 */
  public getOverlapping(id: SpatialId): SpatialIdIter<[FlexId, V]> {
    return new SpatialIdIter(this.owner.raw.getOverlapping(encodeId(id)));
  }

  /** {@link SpatialIdMap.remove} と異なり切り取らず、`id` と重なる ID をそのまま取り除き、値と組にして返す。 */
  public removeOverlapping(id: SpatialId): SpatialIdIter<[FlexId, V]> {
    return new SpatialIdIter(this.owner.raw.removeOverlapping(encodeId(id)));
  }

  /** `id` と面で接している ID を、重複なく値と組にして返す。`id` 自身と重なる ID は除く。 */
  public spatialFaceNeighbors(id: SpatialId): SpatialIdIter<[FlexId, V]> {
    return new SpatialIdIter(this.owner.raw.spatialFaceNeighbors(encodeId(id)));
  }

  /**
   * 時間方向に隣り合う同じ値の ID をつなげた {@link RangeId} を、値と組にして返す。空間の解像度は変えない。
   *
   * `allowedIntervals` を省くと、各区間はそれを表せる最も粗い単位（`gcd(開始秒, 幅)`）の1Segmentになる。
   * {@link time!AllowedIntervals} を渡すと、その候補のうち区間を割り切る最も粗い単位で表す。
   */
  public reconstructedTimeRanges(
    allowedIntervals?: AllowedIntervals,
  ): [RangeId, V][] {
    return decodeEntries(
      this.owner.raw.reconstructedTimeRanges(encodeIntervals(allowedIntervals)),
      decodeIds,
    );
  }

  /** {@link SpatialIdMap.reconstructedTimeRanges} を、マップ全体の最大ズームレベルにそろえた {@link SingleId} に展開して返す。 */
  public flatSingleIds(allowedIntervals?: AllowedIntervals): [SingleId, V][] {
    return decodeEntries(
      this.owner.raw.flatSingleIds(encodeIntervals(allowedIntervals)),
      decodeSingleIds,
    );
  }

  /** 和を新しく作る。両方に値がある場所は、このマップの値を使う。 */
  public union<W extends SpatialIdValue>(
    other: SpatialIdMap<W>,
  ): SpatialIdMap<V | W> {
    return SpatialIdMap.wrap(this.owner.raw.union(other.owner.raw));
  }

  /** `other` にも値がある場所だけを残し、このマップの値を使ったマップを新しく作る。 */
  public intersection(other: SpatialIdMap<SpatialIdValue>): SpatialIdMap<V> {
    return SpatialIdMap.wrap(this.owner.raw.intersection(other.owner.raw));
  }

  /** `other` に値がある場所を取り除いたマップを新しく作る。 */
  public difference(other: SpatialIdMap<SpatialIdValue>): SpatialIdMap<V> {
    return SpatialIdMap.wrap(this.owner.raw.difference(other.owner.raw));
  }

  /**
   * `for...of` で取り出せる組の数。
   *
   * 内部では同じ値を持つ隣り合った場所をまとめて持つので、挿入した回数とは一致しない。
   */
  public count(): number {
    return this.owner.raw.count();
  }

  /** 空かどうかを判定する。 */
  public isEmpty(): boolean {
    return this.owner.raw.isEmpty();
  }

  /** すべての値を取り除く。 */
  public clear(): void {
    this.owner.raw.clear();
  }

  /** マップの中身を返す。{@link SpatialIdIter.flexIds} で、内部で持つ {@link FlexId} のまま受け取れる。 */
  public iter(): SpatialIdIter<[FlexId, V]> {
    return new SpatialIdIter(this.owner.raw.entries());
  }

  /** マップの中身を {@link RangeId} と値の組で返す。最初の組を取り出した時点の中身を返す。 */
  public *[Symbol.iterator](): Generator<[RangeId, V]> {
    yield* this.iter();
  }

  /**
   * {@link SpatialIdJson} に変換する。`JSON.stringify(map)` で JSON 文字列にできる。
   *
   * 値は重複を除いて `value` に並べ、各 ID は `ref` でその添字を指す。値は `===` で比べる。
   * 時間方向に隣り合う ID は、{@link time!AllowedIntervals.calendar} の単位でつなげて書き出す。
   */
  public toJSON(): SpatialIdJson<V> {
    const value: V[] = [];
    const refs = new Map<V, number>();
    const ids = this.reconstructedTimeRanges(AllowedIntervals.calendar()).map(
      ([id, v]) => {
        let ref = refs.get(v);
        if (ref === undefined) {
          ref = value.push(v) - 1;
          refs.set(v, ref);
        }
        return encodeJsonEntry(id, ref);
      },
    );
    return encodeJsonDocument({ name: "", value, ids });
  }

  /**
   * Wasm のメモリをすぐに解放する。呼ばなくても、GC で回収されたときに解放される。
   *
   * `using` で宣言すると、スコープを抜けたときに自動で呼ばれる。
   *
   * ```ts
   * {
   *   using map = SpatialIdMap.create(entries);
   *   console.log(map.count());
   * } // ここで解放される
   * ```
   *
   * `using` を使えないときは、`map[Symbol.dispose]()` で直接呼ぶ。
   * 解放したあとにほかのメソッドを呼んだり、演算に渡したりすると例外を投げる。2回目以降の呼び出しは何もしない。
   */
  public [Symbol.dispose](): void {
    this.owner.dispose();
  }
}
