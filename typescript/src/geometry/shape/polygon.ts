import type { SingleId } from "../../spatial-id/singleId.js";
import { ZoomLevel } from "../../spatial-id/zoomLevel.js";
import { decodeSingleIds, wasm } from "../../wasm/runtime.js";
import { Coordinate } from "../coordinate.js";
import { Epsilon } from "../epsilon.js";
import { callGeometryWasm, decodeCoords, encodeCoords } from "../wasm.js";
import type { Line } from "./line.js";
import { Shape } from "./shape.js";
import { Triangle } from "./triangle.js";

/**
 * 同一平面上にある頂点の列で表す多角形。
 *
 * @category Shape
 */
export class Polygon extends Shape {
  private readonly _vertices: readonly Coordinate[];

  private constructor(vertices: readonly Coordinate[]) {
    super();
    this._vertices = vertices;
  }

  /**
   * 頂点の列から {@link Polygon} を作成する。
   *
   * 次の整理と検証を行う。
   * - 直前の頂点と `epsilon` 以内の頂点を取り除く
   * - 始点と終点が `epsilon` 以内なら、終点を取り除く
   *
   * @throws {@link GeometryError} `PolygonTooFewVertices` 正規化後の頂点が 3 未満のとき
   * @throws {@link GeometryError} `PolygonZeroArea` 面積が 0（共線など）のとき
   * @throws {@link GeometryError} `PolygonSelfIntersecting` リングが自己交差しているとき
   */
  public static create(
    rawPoints: readonly Coordinate[],
    epsilon: Epsilon = Epsilon.DEFAULT,
  ): Polygon {
    const normalized = callGeometryWasm(() =>
      wasm().geometryPolygonCreate(encodeCoords(rawPoints), epsilon.asMeters()),
    );
    return new Polygon(decodeCoords(normalized));
  }

  /**
   * 検証済みの頂点列から {@link Polygon} を作成する。
   *
   * @internal
   */
  public static createUnchecked(vertices: readonly Coordinate[]): Polygon {
    return new Polygon(vertices);
  }

  /** 頂点の列。 */
  public get vertices(): readonly Coordinate[] {
    return this._vertices;
  }

  public center(): Coordinate {
    return Coordinate.centroid(this._vertices);
  }

  /** 頂点の {@link Coordinate} に分解する。 */
  public expandCoordinates(): Coordinate[] {
    return [...this._vertices];
  }

  /** 三角形分割したときの、各三角形の辺を {@link Line} で返す。 */
  public expandLines(): Line[] {
    return this.expandTriangles().flatMap((t) => t.expandLines());
  }

  /** {@link Triangle} に分割する。 */
  public expandTriangles(): Triangle[] {
    const coords = decodeCoords(
      callGeometryWasm(() =>
        wasm().geometryPolygonExpandTriangles(encodeCoords(this._vertices)),
      ),
    );
    const result: Triangle[] = [];
    for (let i = 0; i + 2 < coords.length; i += 3) {
      result.push(
        Triangle.create([
          coords[i] as Coordinate,
          coords[i + 1] as Coordinate,
          coords[i + 2] as Coordinate,
        ]),
      );
    }
    return result;
  }

  public coverSingleIds(z: number): SingleId[] {
    const zoom = ZoomLevel.create(z);
    const ids = callGeometryWasm(() =>
      wasm().geometryPolygonCoverSingleIds(
        encodeCoords(this._vertices),
        zoom.value,
      ),
    );
    return decodeSingleIds(ids);
  }
}
