import type { RangeId } from "../../spatial-id/rangeId.js";
import type { SingleId } from "../../spatial-id/singleId.js";
import { ZoomLevel } from "../../spatial-id/zoomLevel.js";
import { decodeIds, decodeSingleIds, wasm } from "../../wasm/runtime.js";
import { Coordinate } from "../coordinate.js";
import { Epsilon } from "../epsilon.js";
import { callGeometryWasm, encodeRings } from "../wasm.js";
import type { Line } from "./line.js";
import type { Polygon } from "./polygon.js";
import { Shape } from "./shape.js";
import type { Triangle } from "./triangle.js";

/**
 * 閉じた面で囲まれた立体。{@link Polygon} の集まりで表す。
 *
 * 面の辺がすべて偶数回現れる（隙間なく閉じている）ことを、作成時に検証する。
 *
 * @category Shape
 */
export class Solid extends Shape {
  private readonly _polygons: readonly Polygon[];
  private readonly _epsilon: Epsilon;

  private constructor(polygons: readonly Polygon[], epsilon: Epsilon) {
    super();
    this._polygons = polygons;
    this._epsilon = epsilon;
  }

  /**
   * 面の集まりから {@link Solid} を作成する。頂点を持たない面は取り除く。
   * 辺の一致は、ECEF 座標を `epsilon` 刻みに丸めて判定する。
   *
   * @throws {@link GeometryError} `SolidNotWatertight` 有効な面がない、または閉じていないとき
   */
  public static create(
    polygons: readonly Polygon[],
    epsilon: Epsilon = Epsilon.DEFAULT,
  ): Solid {
    const filtered = polygons.filter((p) => p.vertices.length > 0);
    const [coords, ringLens] = encodeRings(filtered.map((p) => p.vertices));
    callGeometryWasm(() =>
      wasm().geometrySolidValidate(coords, ringLens, epsilon.asMeters()),
    );
    return new Solid(filtered, epsilon);
  }

  /** 面を構成する {@link Polygon}。 */
  public get polygons(): readonly Polygon[] {
    return this._polygons;
  }

  public center(): Coordinate {
    return Coordinate.centroid(this.expandCoordinates());
  }

  /** 全面の頂点を {@link Coordinate} に分解する。 */
  public expandCoordinates(): Coordinate[] {
    return this._polygons.flatMap((p) => p.expandCoordinates());
  }

  /** 全面を三角形分割したときの、各三角形の辺を {@link Line} で返す。 */
  public expandLines(): Line[] {
    return this._polygons.flatMap((p) => p.expandLines());
  }

  /** 全面を {@link Triangle} に分割する。 */
  public expandTriangles(): Triangle[] {
    return this._polygons.flatMap((p) => p.expandTriangles());
  }

  /** 面の {@link Polygon} を返す。 */
  public expandPolygons(): Polygon[] {
    return [...this._polygons];
  }

  /**
   * 立体が覆う {@link SingleId} を返す。内部も含む。
   *
   * @throws {@link spatial-id!SpatialIdError} `ZOutOfRange` `z` が範囲外のとき
   */
  public coverSingleIds(z: number): SingleId[] {
    const zoom = ZoomLevel.create(z);
    const [coords, ringLens] = encodeRings(
      this._polygons.map((p) => p.vertices),
    );
    const ids = callGeometryWasm(() =>
      wasm().geometrySolidCoverSingleIds(
        coords,
        ringLens,
        this._epsilon.asMeters(),
        zoom.value,
      ),
    );
    return decodeSingleIds(ids);
  }

  /**
   * 立体が覆う範囲を、F 方向に連続する {@link RangeId} で返す。内部も含む。
   * {@link Solid.coverSingleIds} と同じ範囲を、より少ない件数で表す。
   *
   * @throws {@link spatial-id!SpatialIdError} `ZOutOfRange` `z` が範囲外のとき
   */
  public coverRangeIds(z: number): RangeId[] {
    const zoom = ZoomLevel.create(z);
    const [coords, ringLens] = encodeRings(
      this._polygons.map((p) => p.vertices),
    );
    const ids = callGeometryWasm(() =>
      wasm().geometrySolidCoverRangeIds(
        coords,
        ringLens,
        this._epsilon.asMeters(),
        zoom.value,
      ),
    );
    return decodeIds(ids);
  }
}
