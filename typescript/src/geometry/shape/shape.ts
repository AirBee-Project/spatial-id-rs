import type { SingleId } from "../../spatial-id/singleId.js";
import type { Coordinate } from "../coordinate.js";

/**
 * 現実空間の図形に共通する性質。
 *
 * @category Shape
 */
export abstract class Shape {
  /** 図形の中心を返す。 */
  public abstract center(): Coordinate;

  /**
   * 図形が覆う、ズームレベル `z` の {@link SingleId} を返す。重複はない。
   *
   * @throws {@link spatial-id!SpatialIdError} `ZOutOfRange` `z` が範囲外のとき
   * @throws {@link GeometryError} 計算の途中で座標が範囲外になったとき
   */
  public abstract coverSingleIds(z: number): SingleId[];
}
