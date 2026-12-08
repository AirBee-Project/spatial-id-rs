import type { SingleId } from "../../spatial-id/singleId.js";
import { ZoomLevel } from "../../spatial-id/zoomLevel.js";
import { decodeSingleIds, wasm } from "../../wasm/runtime.js";
import type { Coordinate } from "../coordinate.js";
import { GeometryError } from "../error.js";
import { callGeometryWasm } from "../wasm.js";
import { Shape } from "./shape.js";

/**
 * 中心と半径（m）で表す球。
 *
 * @category Shape
 */
export class Sphere extends Shape {
  private readonly _center: Coordinate;
  /** 半径（m）。 */
  public readonly radiusM: number;

  private constructor(center: Coordinate, radiusM: number) {
    super();
    this._center = center;
    this.radiusM = radiusM;
  }

  /**
   * 中心と半径から {@link Sphere} を作成する。
   *
   * @throws {@link GeometryError} `RadiusNegative` `radiusM` が正でない（`NaN` を含む）とき
   */
  public static create(center: Coordinate, radiusM: number): Sphere {
    if (!(radiusM > 0)) {
      throw new GeometryError({ kind: "RadiusNegative", radius: radiusM });
    }
    return new Sphere(center, radiusM);
  }

  public center(): Coordinate {
    return this._center;
  }

  /**
   * 球が覆う {@link SingleId} を返す。内部も含む。
   *
   * @throws {@link spatial-id!SpatialIdError} `ZOutOfRange` `z` が範囲外のとき
   * @throws {@link GeometryError} 球が座標の範囲を超えるとき
   */
  public coverSingleIds(z: number): SingleId[] {
    const zoom = ZoomLevel.create(z);
    const ids = callGeometryWasm(() =>
      wasm().geometrySphereCoverSingleIds(
        this._center.latitude,
        this._center.longitude,
        this._center.altitude,
        this.radiusM,
        zoom.value,
      ),
    );
    return decodeSingleIds(ids);
  }
}
