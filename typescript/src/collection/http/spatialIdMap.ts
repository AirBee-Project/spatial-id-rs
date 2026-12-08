import type { FlexId } from "../../spatial-id/flexId.js";
import type { RangeId } from "../../spatial-id/rangeId.js";
import type { SingleId } from "../../spatial-id/singleId.js";
import type { SpatialId } from "../../spatial-id/spatialId.js";
import type { AllowedIntervals } from "../../time/allowedIntervals.js";
import { SpatialIdIter } from "../iter.js";
import type { SpatialIdValue } from "../mem/spatialIdMap.js";
import {
  decodeEntries,
  decodeIds,
  decodeSingleIds,
  encodeId,
  encodeIntervals,
  type RawHttpMap,
  RawOwner,
  resolveUrl,
  wasm,
} from "../raw.js";

/**
 * {@link SpatialIdMap} で開くファイルに記録された値の型名。
 *
 * `empty` は `undefined` で、整数の型は `number` で読む。`uint64` と `int64` も読めるが、`Number.MAX_SAFE_INTEGER` を超える値を読むと失敗する。
 */
export type DiskValueType =
  | "empty"
  | "uint8"
  | "uint16"
  | "uint32"
  | "uint64"
  | "int8"
  | "int16"
  | "int32"
  | "int64"
  | "boolean"
  | "string";

/**
 * {@link DiskValueType} の値を JS で表す型。
 *
 * @inline
 */
type DiskValueOf<T extends DiskValueType> = T extends "empty"
  ? undefined
  : T extends "boolean"
    ? boolean
    : T extends "string"
      ? string
      : number;

/**
 * disk 形式のファイルを HTTP の Range リクエストで読む、読み取り専用のマップ。
 *
 * {@link SpatialIdMap.open} で開く。読み出しのメソッドは、必要なページだけを取得して Promise で返す。
 * 一度取得したページは解放するまで持ち、同じページを取得し直さない。
 *
 * ```ts
 * const map = await SpatialIdMap.open("https://example.com/risk.sid", "uint32");
 * console.log(await map.get(SingleId.create(20, 0, 931000, 412000)));
 * ```
 *
 * ファイルを配信するサーバーは、次を満たす必要がある。
 *
 * - Range リクエストに `206 Partial Content` で応える。
 * - 別のオリジンから読むときは CORS を許可する。開いたあとのファイルの置き換えに気づくには、
 *   `Access-Control-Expose-Headers: ETag` で ETag を公開し、`If-Match` ヘッダーを付けたプリフライトを許可する。
 *   ETag を公開しなくても読めるが、置き換えたファイルを古いページと混ぜて読むことがある。
 */
export class SpatialIdMap<V extends SpatialIdValue = number>
  implements Disposable
{
  private owner: RawOwner<RawHttpMap>;

  private constructor(raw: RawHttpMap) {
    this.owner = new RawOwner(raw);
  }

  /**
   * `url` のファイルを開く。`valueType` はファイルに記録した値の型名で、異なる型名を渡すと失敗する。
   *
   * 相対 URL は、ブラウザではページの URL を基準に解決する。
   *
   * @throws `TypeError` `url` を解決できないとき、または `valueType` が {@link DiskValueType} でないとき
   * @throws `Error` 取得に失敗したとき、ファイルが disk 形式でないとき、または値の型名が異なるとき
   */
  public static async open<T extends DiskValueType>(
    url: string | URL,
    valueType: T,
  ): Promise<SpatialIdMap<DiskValueOf<T>>> {
    const raw = await wasm().HttpSpatialIdMap.open(resolveUrl(url), valueType);
    return new SpatialIdMap(raw);
  }

  /**
   * `id` と重なる部分を `id` で切り取り、値と組にして返す。
   *
   * @throws `RangeError` 整数の値が `Number.MAX_SAFE_INTEGER` を超えるとき
   * @throws `Error` 取得に失敗したとき、またはファイルが開いたあとに置き換えられたとき
   */
  public async get(id: SpatialId): Promise<SpatialIdIter<[FlexId, V]>> {
    return new SpatialIdIter(await this.owner.raw.get(encodeId(id)));
  }

  /** {@link SpatialIdMap.get} と異なり切り取らず、`id` と重なる ID をそのまま値と組にして返す。 */
  public async getOverlapping(
    id: SpatialId,
  ): Promise<SpatialIdIter<[FlexId, V]>> {
    return new SpatialIdIter(await this.owner.raw.getOverlapping(encodeId(id)));
  }

  /**
   * 時間方向に隣り合う同じ値の ID をつなげた {@link RangeId} を、値と組にして返す。ファイル全体を読む。
   *
   * `allowedIntervals` の扱いは {@link collection/mem!SpatialIdMap.reconstructedTimeRanges} と同じ。
   */
  public async reconstructedTimeRanges(
    allowedIntervals?: AllowedIntervals,
  ): Promise<[RangeId, V][]> {
    return decodeEntries(
      await this.owner.raw.reconstructedTimeRanges(
        encodeIntervals(allowedIntervals),
      ),
      decodeIds,
    );
  }

  /** {@link SpatialIdMap.reconstructedTimeRanges} を、マップ全体の最大ズームレベルにそろえた {@link SingleId} に展開して返す。 */
  public async flatSingleIds(
    allowedIntervals?: AllowedIntervals,
  ): Promise<[SingleId, V][]> {
    return decodeEntries(
      await this.owner.raw.flatSingleIds(encodeIntervals(allowedIntervals)),
      decodeSingleIds,
    );
  }

  /** ファイルに記録された {@link FlexId} の数。ファイル全体を読む。 */
  public count(): Promise<number> {
    return this.owner.raw.count();
  }

  /** 空かどうかを判定する。開いたときに読んだ情報で判定し、取得はしない。 */
  public isEmpty(): boolean {
    return this.owner.raw.isEmpty();
  }

  /**
   * 取得したページを持つ Wasm のメモリを解放する。呼ばなくても、GC で回収されたときに解放される。
   *
   * 読み出し中の Promise は、解放したあとも最後まで読む。
   * 解放したあとにほかのメソッドを呼ぶと例外を投げる。2回目以降の呼び出しは何もしない。
   */
  public [Symbol.dispose](): void {
    this.owner.dispose();
  }
}
