import type { SingleId } from "../../spatial-id/singleId.js";
import { ZoomLevel } from "../../spatial-id/zoomLevel.js";
import { decodeSingleIds, wasm } from "../../wasm/runtime.js";
import { Coordinate } from "../coordinate.js";
import { callGeometryWasm, encodeCoords } from "../wasm.js";
import { Shape } from "./shape.js";

/**
 * 2 点を結ぶ線分。
 *
 * @category Shape
 */
export class Line extends Shape {
  /** 線分の両端。 */
  public readonly points: readonly [Coordinate, Coordinate];

  private constructor(points: readonly [Coordinate, Coordinate]) {
    super();
    this.points = points;
  }

  /** 両端の座標から {@link Line} を作成する。 */
  public static create(points: readonly [Coordinate, Coordinate]): Line {
    return new Line([points[0], points[1]]);
  }

  public center(): Coordinate {
    return Coordinate.centroid(this.points);
  }

  /** 両端の {@link Coordinate} に分解する。 */
  public expandCoordinates(): Coordinate[] {
    return [...this.points];
  }

  /**
   * 線分が通る {@link SingleId} を、始点側から順に返す。
   *
   * @throws {@link spatial-id!SpatialIdError} `ZOutOfRange` `z` が範囲外のとき
   */
  public coverSingleIds(z: number): SingleId[] {
    const zoom = ZoomLevel.create(z);
    const ids = callGeometryWasm(() =>
      wasm().geometryLineCoverSingleIds(encodeCoords(this.points), zoom.value),
    );
    return decodeSingleIds(ids);
  }

  /**
   * 折れ線が通る {@link SingleId} を返す。重複は取り除かない。
   * 点が 1 つなら、その点を含むボクセルだけを返す。
   *
   * @throws {@link spatial-id!SpatialIdError} `ZOutOfRange` `z` が範囲外のとき
   * @internal
   */
  public static coverPolyline(
    coordinates: readonly Coordinate[],
    z: number,
  ): SingleId[] {
    if (coordinates.length === 1) {
      return [(coordinates[0] as Coordinate).singleId(z)];
    }
    const ids: SingleId[] = [];
    for (let i = 0; i + 1 < coordinates.length; i++) {
      ids.push(
        ...Line.create([
          coordinates[i] as Coordinate,
          coordinates[i + 1] as Coordinate,
        ]).coverSingleIds(z),
      );
    }
    return ids;
  }
}
