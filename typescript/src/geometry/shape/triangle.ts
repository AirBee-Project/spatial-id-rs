import type { SingleId } from "../../spatial-id/singleId.js";
import { ZoomLevel } from "../../spatial-id/zoomLevel.js";
import { decodeSingleIds, wasm } from "../../wasm/runtime.js";
import { Coordinate } from "../coordinate.js";
import { callGeometryWasm, encodeCoords } from "../wasm.js";
import { Line } from "./line.js";
import { Shape } from "./shape.js";

/**
 * 3 点で表す三角形。
 *
 * @category Shape
 */
export class Triangle extends Shape {
  /** 三角形の 3 頂点。 */
  public readonly points: readonly [Coordinate, Coordinate, Coordinate];

  private constructor(points: readonly [Coordinate, Coordinate, Coordinate]) {
    super();
    this.points = points;
  }

  /** 3 頂点の座標から {@link Triangle} を作成する。 */
  public static create(
    points: readonly [Coordinate, Coordinate, Coordinate],
  ): Triangle {
    return new Triangle([points[0], points[1], points[2]]);
  }

  public center(): Coordinate {
    return Coordinate.centroid(this.points);
  }

  /** 面積（m²）。ECEF 上の平面として求める。 */
  public area(): number {
    return callGeometryWasm(() =>
      wasm().geometryTriangleArea(encodeCoords(this.points)),
    );
  }

  /** 3 頂点の {@link Coordinate} に分解する。 */
  public expandCoordinates(): Coordinate[] {
    return [...this.points];
  }

  /** 3 辺の {@link Line} に分解する。 */
  public expandLines(): Line[] {
    const [p0, p1, p2] = this.points;
    return [
      Line.create([p0, p1]),
      Line.create([p1, p2]),
      Line.create([p2, p0]),
    ];
  }

  public coverSingleIds(z: number): SingleId[] {
    const zoom = ZoomLevel.create(z);
    const ids = callGeometryWasm(() =>
      wasm().geometryTriangleCoverSingleIds(
        encodeCoords(this.points),
        zoom.value,
      ),
    );
    return decodeSingleIds(ids);
  }
}
