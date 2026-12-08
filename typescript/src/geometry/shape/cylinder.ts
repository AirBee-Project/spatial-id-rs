import type { RangeId } from "../../spatial-id/rangeId.js";
import type { SingleId } from "../../spatial-id/singleId.js";
import { ZoomLevel } from "../../spatial-id/zoomLevel.js";
import { decodeIds, decodeSingleIds, wasm } from "../../wasm/runtime.js";
import { Coordinate } from "../coordinate.js";
import { Epsilon } from "../epsilon.js";
import { GeometryError } from "../error.js";
import { callGeometryWasm, decodeCoords, encodeCoords } from "../wasm.js";
import { Polygon } from "./polygon.js";
import { Shape } from "./shape.js";
import { Solid } from "./solid.js";

/**
 * 両端の中心と半径（m）で表す円柱。
 *
 * @category Shape
 */
export class Cylinder extends Shape {
  /** 一方の底面の中心。 */
  public readonly start: Coordinate;
  /** もう一方の底面の中心。 */
  public readonly end: Coordinate;
  /** 半径（m）。 */
  public readonly radiusM: number;

  private constructor(start: Coordinate, end: Coordinate, radiusM: number) {
    super();
    this.start = start;
    this.end = end;
    this.radiusM = radiusM;
  }

  /**
   * 両端の中心と半径から {@link Cylinder} を作成する。
   *
   * @throws {@link GeometryError} `RadiusNegative` `radiusM` が正でない（`NaN` を含む）とき
   */
  public static create(
    start: Coordinate,
    end: Coordinate,
    radiusM: number,
  ): Cylinder {
    if (!(radiusM > 0)) {
      throw new GeometryError({ kind: "RadiusNegative", radius: radiusM });
    }
    return new Cylinder(start, end, radiusM);
  }

  public center(): Coordinate {
    return Coordinate.centroid([this.start, this.end]);
  }

  /**
   * 円柱を 57 角柱で近似した {@link Solid} を返す。
   * 頂点は共有されて一致するので、許容誤差は `0` にしている。
   */
  public roughSolid(): Solid {
    return Solid.create(this.roughSurfacesWithZ(0), Epsilon.ZERO);
  }

  /**
   * ズームレベル `z` のボクセルに対して十分細かくなるよう、分割数を増やした近似の面を返す。
   * 分割数は 57 以上で、半径が大きいほど増える。
   *
   * @throws {@link spatial-id!SpatialIdError} `ZOutOfRange` `z` が範囲外のとき
   */
  public roughSurfacesWithZ(z: number): Polygon[] {
    const zoom = ZoomLevel.create(z);
    const [rawCoords, ringLens] = callGeometryWasm(() =>
      wasm().geometryCylinderRoughSurfacesWithZ(
        encodeCoords([this.start, this.end]),
        this.radiusM,
        zoom.value,
      ),
    );
    const all = decodeCoords(rawCoords);
    const polygons: Polygon[] = [];
    let offset = 0;
    for (let i = 0; i < ringLens.length; i++) {
      const len = ringLens[i] as number;
      polygons.push(Polygon.createUnchecked(all.slice(offset, offset + len)));
      offset += len;
    }
    return polygons;
  }

  /**
   * 円柱が覆う {@link SingleId} を返す。内部も含む。
   *
   * @throws {@link spatial-id!SpatialIdError} `ZOutOfRange` `z` が範囲外のとき
   */
  public coverSingleIds(z: number): SingleId[] {
    const zoom = ZoomLevel.create(z);
    const ids = callGeometryWasm(() =>
      wasm().geometryCylinderCoverSingleIds(
        encodeCoords([this.start, this.end]),
        this.radiusM,
        zoom.value,
      ),
    );
    return decodeSingleIds(ids);
  }

  /**
   * 円柱が覆う範囲を {@link RangeId} で返す。{@link Cylinder.coverSingleIds} と同じ範囲を表す。
   *
   * @throws {@link spatial-id!SpatialIdError} `ZOutOfRange` `z` が範囲外のとき
   */
  public coverRangeIds(z: number): RangeId[] {
    const zoom = ZoomLevel.create(z);
    const ids = callGeometryWasm(() =>
      wasm().geometryCylinderCoverRangeIds(
        encodeCoords([this.start, this.end]),
        this.radiusM,
        zoom.value,
      ),
    );
    return decodeIds(ids);
  }
}
