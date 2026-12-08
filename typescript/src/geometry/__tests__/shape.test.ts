import { describe, expect, it } from "vitest";
import { Coordinate } from "../coordinate.js";
import { Epsilon } from "../epsilon.js";
import { GeometryError } from "../error.js";
import { Cylinder } from "../shape/cylinder.js";
import { Line } from "../shape/line.js";
import { Polygon } from "../shape/polygon.js";
import { Solid } from "../shape/solid.js";
import { Sphere } from "../shape/sphere.js";
import { Triangle } from "../shape/triangle.js";
import { Tube } from "../shape/tube.js";

function sorted(ids: readonly { toString(): string }[]): string[] {
  return ids.map((id) => id.toString()).sort();
}

function coord(lat: number, lon: number, alt: number) {
  return Coordinate.create(lat, lon, alt);
}

function geometryErrorKind(fn: () => unknown): string {
  try {
    fn();
  } catch (e) {
    if (e instanceof GeometryError) {
      return e.info.kind;
    }
    throw e;
  }
  return "none";
}

describe("Line.coverSingleIds", () => {
  it("両端のボクセルを含む", () => {
    const a = coord(35.681, 139.766, 0);
    const b = coord(35.682, 139.767, 60);
    const ids = sorted(Line.create([a, b]).coverSingleIds(22));
    expect(ids).toContain(a.singleId(22).toString());
    expect(ids).toContain(b.singleId(22).toString());
  });

  it("折れ線は個々の線分の和と同じ", () => {
    const p0 = coord(35.68, 139.765, 0);
    const p1 = coord(35.682, 139.766, 0);
    const p2 = coord(35.683, 139.768, 0);
    const polyline = new Set(
      Line.coverPolyline([p0, p1, p2], 20).map((id) => id.toString()),
    );
    const expectedIds = new Set([
      ...Line.create([p0, p1])
        .coverSingleIds(20)
        .map((id) => id.toString()),
      ...Line.create([p1, p2])
        .coverSingleIds(20)
        .map((id) => id.toString()),
    ]);
    expect(polyline).toEqual(expectedIds);
  });
});

describe("Triangle", () => {
  it("頂点のボクセルを含む", () => {
    const p0 = coord(35.681, 139.766, 10);
    const p1 = coord(35.682, 139.766, 10);
    const p2 = coord(35.681, 139.767, 10);
    const tri = Triangle.create([p0, p1, p2]);
    const ids = sorted(tri.coverSingleIds(22));
    for (const p of [p0, p1, p2]) {
      expect(ids).toContain(p.singleId(22).toString());
    }
  });

  it("面積を求められる", () => {
    const tri = Triangle.create([
      coord(35, 139, 0),
      coord(35.001, 139, 0),
      coord(35, 139.001, 0),
    ]);
    // 約 111m × 91m の直角三角形
    expect(tri.area()).toBeGreaterThan(4_500);
    expect(tri.area()).toBeLessThan(5_500);
  });

  it("expandLines は 3 辺を返す", () => {
    const p0 = coord(35, 139, 10);
    const p1 = coord(35.0002, 139, 10);
    const p2 = coord(35, 139.0002, 10);
    const lines = Triangle.create([p0, p1, p2]).expandLines();
    expect(lines.map((l) => l.points)).toEqual([
      [p0, p1],
      [p1, p2],
      [p2, p0],
    ]);
  });
});

describe("Polygon", () => {
  it("許容誤差内で連続する頂点を同一視し、頂点が 3 未満なら PolygonTooFewVertices を投げる", () => {
    const p0 = coord(35.0, 139.0, 0);
    const p1 = coord(35.0, 139.001, 0);
    const p2 = coord(35.001, 139.0, 0);
    const pClose = coord(35.000999, 138.999999, 0);

    const loose = Polygon.create([p0, p1, p2, pClose], Epsilon.fromMeters(1));
    expect(loose.vertices).toHaveLength(3);

    const strict = Polygon.create([p0, p1, p2, pClose], Epsilon.ZERO);
    expect(strict.vertices).toHaveLength(4);

    expect(geometryErrorKind(() => Polygon.create([p0, p1]))).toBe(
      "PolygonTooFewVertices",
    );
    expect(geometryErrorKind(() => Polygon.create([p0, p0, p0]))).toBe(
      "PolygonTooFewVertices",
    );
  });

  it("始点と終点が一致していれば終点を取り除く", () => {
    const p0 = coord(35.0, 139.0, 0);
    const p1 = coord(35.0, 139.001, 0);
    const p2 = coord(35.001, 139.0, 0);
    expect(Polygon.create([p0, p1, p2, p0]).vertices).toEqual([p0, p1, p2]);
  });

  it("共線な頂点列は PolygonZeroArea を投げる", () => {
    const p0 = coord(35.0, 139.0, 0);
    const p1 = coord(35.0, 139.0, 10);
    const p2 = coord(35.0, 139.0, 20);
    expect(geometryErrorKind(() => Polygon.create([p0, p1, p2]))).toBe(
      "PolygonZeroArea",
    );
  });

  it("自己交差するリングは PolygonSelfIntersecting を投げる", () => {
    const p0 = coord(35.0, 139.0, 0);
    const p1 = coord(35.001, 139.001, 0);
    const p2 = coord(35.0, 139.001, 0);
    const p3 = coord(35.001, 139.0, 0);
    expect(geometryErrorKind(() => Polygon.create([p0, p1, p2, p3]))).toBe(
      "PolygonSelfIntersecting",
    );
  });

  it("四角形は 2 つの三角形に分割され、頂点のボクセルを覆う", () => {
    const p0 = coord(35.681, 139.766, 10);
    const polygon = Polygon.create([
      p0,
      coord(35.684, 139.766, 10),
      coord(35.684, 139.769, 10),
      coord(35.681, 139.769, 10),
    ]);
    expect(polygon.expandTriangles()).toHaveLength(2);
    expect(polygon.expandLines()).toHaveLength(6);
    expect(sorted(polygon.coverSingleIds(18))).toContain(
      p0.singleId(18).toString(),
    );
  });
});

describe("Sphere", () => {
  it("中心のボクセルを含む", () => {
    const center = coord(35.681, 139.766, 10);
    const sphere = Sphere.create(center, 30);
    expect(sorted(sphere.coverSingleIds(20))).toContain(
      center.singleId(20).toString(),
    );
  });

  it("半径が正でなければ RadiusNegative を投げる", () => {
    for (const radius of [0, -1, Number.NaN]) {
      expect(
        geometryErrorKind(() => Sphere.create(coord(35, 139, 0), radius)),
      ).toBe("RadiusNegative");
    }
  });
});

describe("Cylinder", () => {
  it("coverRangeIds は coverSingleIds と同じ範囲を表す", () => {
    const cylinder = Cylinder.create(
      coord(35.681, 139.766, 0),
      coord(35.682, 139.767, 32),
      5,
    );
    const fromRanges = new Set<string>();
    for (const range of cylinder.coverRangeIds(18)) {
      for (const id of range.singleIds()) {
        fromRanges.add(id.toString());
      }
    }
    const fromSingles = new Set(
      cylinder.coverSingleIds(18).map((id) => id.toString()),
    );
    expect(fromRanges).toEqual(fromSingles);
    expect(fromSingles.size).toBeGreaterThan(0);
  });

  it("半径が正でなければ RadiusNegative を投げる", () => {
    expect(
      geometryErrorKind(() =>
        Cylinder.create(coord(35, 139, 0), coord(35, 139, 10), 0),
      ),
    ).toBe("RadiusNegative");
  });

  it("roughSurfacesWithZ は半径が大きいほど細かく分割する", () => {
    const small = Cylinder.create(coord(35, 139, 0), coord(35, 139, 10), 1);
    const large = Cylinder.create(coord(35, 139, 0), coord(35, 139, 10), 500);
    expect(small.roughSurfacesWithZ(25)).toHaveLength(57 + 2);
    expect(large.roughSurfacesWithZ(25).length).toBeGreaterThan(57 + 2);
  });
});

describe("Tube", () => {
  it("頂点のボクセルを含む", () => {
    const p0 = coord(35.681, 139.766, 10);
    const p1 = coord(35.682, 139.767, 10);
    const p2 = coord(35.683, 139.766, 10);
    const ids = sorted(Tube.create([p0, p1, p2], 5).coverSingleIds(18));
    for (const p of [p0, p1, p2]) {
      expect(ids).toContain(p.singleId(18).toString());
    }
  });

  it("頂点がなければ空を返す", () => {
    expect(Tube.create([], 5).coverSingleIds(18)).toEqual([]);
  });
});

function tetrahedron(
  p0: Coordinate,
  p1: Coordinate,
  p2: Coordinate,
  p3: Coordinate,
) {
  return Solid.create([
    Polygon.create([p0, p2, p1]),
    Polygon.create([p0, p1, p3]),
    Polygon.create([p1, p2, p3]),
    Polygon.create([p2, p0, p3]),
  ]);
}

describe("Solid", () => {
  it("四面体は頂点のボクセルを含む", () => {
    const p0 = coord(35.0, 139.0, 10);
    const p1 = coord(35.001, 139.0, 10);
    const p2 = coord(35.0, 139.001, 10);
    const p3 = coord(35.0, 139.0, 110);
    const ids = sorted(tetrahedron(p0, p1, p2, p3).coverSingleIds(20));
    for (const p of [p0, p1, p2, p3]) {
      expect(ids).toContain(p.singleId(20).toString());
    }
  });

  it("coverRangeIds は coverSingleIds と同じ範囲を表す", () => {
    const solid = tetrahedron(
      coord(35.0, 139.0, 0),
      coord(35.001, 139.0, 0),
      coord(35.0, 139.001, 0),
      coord(35.0, 139.0, 500),
    );
    const fromRanges = new Set<string>();
    for (const range of solid.coverRangeIds(22)) {
      for (const id of range.singleIds()) {
        fromRanges.add(id.toString());
      }
    }
    const fromSingles = new Set(
      solid.coverSingleIds(22).map((id) => id.toString()),
    );
    expect(fromRanges).toEqual(fromSingles);
    expect(fromSingles.size).toBeGreaterThan(0);
  });

  it("閉じた立方体は内部まで覆う", () => {
    // 低ズームでは各辺が数ボクセルになる、一辺約 1.2km の立方体
    const lat0 = 35.0;
    const lat1 = 35.01;
    const lon0 = 139.0;
    const lon1 = 139.0125;
    const lo = 0;
    const hi = 1_200;
    const p = (la: number, lo2: number, a: number) => coord(la, lo2, a);
    const solid = Solid.create([
      Polygon.create([
        p(lat0, lon0, lo),
        p(lat1, lon0, lo),
        p(lat1, lon1, lo),
        p(lat0, lon1, lo),
      ]),
      Polygon.create([
        p(lat0, lon0, hi),
        p(lat0, lon1, hi),
        p(lat1, lon1, hi),
        p(lat1, lon0, hi),
      ]),
      Polygon.create([
        p(lat0, lon0, lo),
        p(lat0, lon1, lo),
        p(lat0, lon1, hi),
        p(lat0, lon0, hi),
      ]),
      Polygon.create([
        p(lat1, lon0, lo),
        p(lat1, lon0, hi),
        p(lat1, lon1, hi),
        p(lat1, lon1, lo),
      ]),
      Polygon.create([
        p(lat0, lon0, lo),
        p(lat0, lon0, hi),
        p(lat1, lon0, hi),
        p(lat1, lon0, lo),
      ]),
      Polygon.create([
        p(lat0, lon1, lo),
        p(lat1, lon1, lo),
        p(lat1, lon1, hi),
        p(lat0, lon1, hi),
      ]),
    ]);
    const z = 18;
    const ids = solid.coverSingleIds(z);
    const center = coord(35.005, 139.00625, 600).singleId(z);
    expect(sorted(ids)).toContain(center.toString());
  });

  it("閉じていなければ SolidNotWatertight を投げる", () => {
    const p0 = coord(35.0, 139.0, 0);
    const p1 = coord(35.001, 139.0, 0);
    const p2 = coord(35.0, 139.001, 0);
    const p3 = coord(35.0, 139.0, 500);
    expect(
      geometryErrorKind(() =>
        Solid.create([
          Polygon.create([p0, p2, p1]),
          Polygon.create([p0, p1, p3]),
          Polygon.create([p1, p2, p3]),
        ]),
      ),
    ).toBe("SolidNotWatertight");
    expect(geometryErrorKind(() => Solid.create([]))).toBe(
      "SolidNotWatertight",
    );
  });

  it("許容誤差を指定しても閉じていれば作成できる", () => {
    const p0 = coord(35.0, 139.0, 0);
    const p1 = coord(35.001, 139.0, 0);
    const p2 = coord(35.0, 139.001, 0);
    const p3 = coord(35.0, 139.0, 500);
    expect(() =>
      Solid.create(
        [
          Polygon.create([p0, p2, p1]),
          Polygon.create([p0, p1, p3]),
          Polygon.create([p1, p2, p3]),
          Polygon.create([p2, p0, p3]),
        ],
        Epsilon.fromMeters(0.001),
      ),
    ).not.toThrow();
  });
});
