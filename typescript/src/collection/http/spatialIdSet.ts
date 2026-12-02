import type { FlexId } from "../../spatial-id/flexId.js";
import type { RangeId } from "../../spatial-id/rangeId.js";
import type { SingleId } from "../../spatial-id/singleId.js";
import type { SpatialId } from "../../spatial-id/spatialId.js";
import type { AllowedIntervals } from "../../time/allowedIntervals.js";
import { SpatialIdIter } from "../iter.js";
import {
  decodeIds,
  decodeSingleIds,
  encodeId,
  encodeIntervals,
  type RawHttpSet,
  RawOwner,
  resolveUrl,
  wasm,
} from "../raw.js";

/**
 * disk 形式のファイルを HTTP の Range リクエストで読む、読み取り専用の集合。
 *
 * {@link SpatialIdSet.open} で開く。取得の仕方とサーバーに求めることは {@link SpatialIdMap} と同じ。
 */
export class SpatialIdSet implements Disposable {
  private owner: RawOwner<RawHttpSet>;

  private constructor(raw: RawHttpSet) {
    this.owner = new RawOwner(raw);
  }

  /**
   * `url` のファイルを開く。値を持つマップとして書いたファイルは開けない。
   *
   * 相対 URL は、ブラウザではページの URL を基準に解決する。
   *
   * @throws `TypeError` `url` を解決できないとき
   * @throws `Error` 取得に失敗したとき、またはファイルが集合の disk 形式でないとき
   */
  public static async open(url: string | URL): Promise<SpatialIdSet> {
    return new SpatialIdSet(
      await wasm().HttpSpatialIdSet.open(resolveUrl(url)),
    );
  }

  /**
   * `id` と重なる部分を `id` で切り取って返す。
   *
   * @throws `Error` 取得に失敗したとき、またはファイルが開いたあとに置き換えられたとき
   */
  public async get(id: SpatialId): Promise<SpatialIdIter<FlexId>> {
    return new SpatialIdIter(await this.owner.raw.get(encodeId(id)));
  }

  /** {@link SpatialIdSet.get} と異なり切り取らず、`id` と重なる ID をそのまま返す。 */
  public async getOverlapping(id: SpatialId): Promise<SpatialIdIter<FlexId>> {
    return new SpatialIdIter(await this.owner.raw.getOverlapping(encodeId(id)));
  }

  /**
   * 時間方向に隣り合う ID をつなげた {@link RangeId} を返す。ファイル全体を読む。
   *
   * `allowedIntervals` の扱いは {@link collection/mem!SpatialIdSet.reconstructedTimeRanges} と同じ。
   */
  public async reconstructedTimeRanges(
    allowedIntervals?: AllowedIntervals,
  ): Promise<RangeId[]> {
    return decodeIds(
      await this.owner.raw.reconstructedTimeRanges(
        encodeIntervals(allowedIntervals),
      ),
    );
  }

  /** {@link SpatialIdSet.reconstructedTimeRanges} を、集合全体の最大ズームレベルにそろえた {@link SingleId} に展開して返す。 */
  public async flatSingleIds(
    allowedIntervals?: AllowedIntervals,
  ): Promise<SingleId[]> {
    return decodeSingleIds(
      await this.owner.raw.flatSingleIds(encodeIntervals(allowedIntervals)),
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
