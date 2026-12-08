import {
  SpatialIdError,
  type SpatialIdErrorInfo,
} from "../spatial-id/error.js";
import { Coordinate } from "./coordinate.js";
import { GeometryError, type GeometryErrorInfo } from "./error.js";

interface RawStructuredError {
  domain?: unknown;
  kind?: unknown;
}

function restoreError(err: unknown): unknown {
  if (typeof err !== "object" || err === null) return err;
  const raw = err as RawStructuredError;
  if (raw.domain === "geometry" && typeof raw.kind === "string") {
    return new GeometryError(raw as unknown as GeometryErrorInfo);
  }
  if (raw.domain === "spatial-id" && typeof raw.kind === "string") {
    return new SpatialIdError(raw as unknown as SpatialIdErrorInfo);
  }
  return err;
}

/** Wasm の geometry 関数を呼び出し、構造化されたエラーを {@link GeometryError} / {@link SpatialIdError} へ復元する。 */
export function callGeometryWasm<T>(fn: () => T): T {
  try {
    return fn();
  } catch (err) {
    throw restoreError(err);
  }
}

export function encodeCoords(coords: readonly Coordinate[]): Float64Array {
  const out = new Float64Array(coords.length * 3);
  for (let i = 0; i < coords.length; i++) {
    const c = coords[i] as Coordinate;
    out[i * 3] = c.latitude;
    out[i * 3 + 1] = c.longitude;
    out[i * 3 + 2] = c.altitude;
  }
  return out;
}

export function decodeCoords(values: Float64Array): Coordinate[] {
  const count = values.length / 3;
  const out = new Array<Coordinate>(count);
  for (let i = 0; i < count; i++) {
    out[i] = Coordinate.createUnchecked(
      values[i * 3] as number,
      values[i * 3 + 1] as number,
      values[i * 3 + 2] as number,
    );
  }
  return out;
}

export function encodeRings(
  rings: readonly (readonly Coordinate[])[],
): [Float64Array, Uint32Array] {
  let totalVerts = 0;
  const ringLens = new Uint32Array(rings.length);
  for (let i = 0; i < rings.length; i++) {
    const len = (rings[i] as readonly Coordinate[]).length;
    ringLens[i] = len;
    totalVerts += len;
  }
  const coords = new Float64Array(totalVerts * 3);
  let offset = 0;
  for (const ring of rings) {
    for (const c of ring) {
      coords[offset++] = c.latitude;
      coords[offset++] = c.longitude;
      coords[offset++] = c.altitude;
    }
  }
  return [coords, ringLens];
}
