import { spawnSync } from "node:child_process";
import { describe, expect, it } from "vitest";
import { enableParallel } from "../../index.js";

const ROOT_URL = new URL("../../index.ts", import.meta.url).href;
const GEOMETRY_URL = new URL("../../geometry/index.ts", import.meta.url).href;
const MEM_URL = new URL("../../collection/mem/index.ts", import.meta.url).href;
const QUERY_URL = new URL("../../query/index.ts", import.meta.url).href;
const SPATIAL_ID_URL = new URL("../../spatial-id/index.ts", import.meta.url)
  .href;

/**
 * `runtime.ts` の初期化状態はモジュール単位で保持されるため、モード遷移の検証は子プロセスを分けて実行する。
 */
function runIsolated(body: string): {
  status: number | null;
  stdout: string;
  stderr: string;
} {
  const code = `
    import * as root from ${JSON.stringify(ROOT_URL)};
    import * as geometry from ${JSON.stringify(GEOMETRY_URL)};
    import * as mem from ${JSON.stringify(MEM_URL)};
    import * as query from ${JSON.stringify(QUERY_URL)};
    import * as spatialId from ${JSON.stringify(SPATIAL_ID_URL)};
    ${body}
  `;
  const result = spawnSync(process.execPath, ["-e", code], {
    encoding: "utf8",
    timeout: 20_000,
  });
  return {
    status: result.status,
    stdout: result.stdout ?? "",
    stderr: result.stderr ?? "",
  };
}

describe("enableParallel", () => {
  it("不正なスレッド数には RangeError を投げる", () => {
    for (const invalid of [0, -1, 1.5, Number.NaN, Number.POSITIVE_INFINITY]) {
      expect(() => enableParallel(invalid)).toThrow(RangeError);
    }
  });

  it("単一スレッド版の初期化あとに呼ぶと Error を投げる", () => {
    const res = runIsolated(`
      const { SingleId } = spatialId;
      const { SpatialIdMap } = mem;
      const { enableParallel } = root;
      new SpatialIdMap([[SingleId.create(20, 0, 0, 0), 1]]);
      try {
        await enableParallel(2);
        console.log("unexpected");
      } catch (e) {
        console.log(e instanceof Error ? "error:" + e.message : "other");
      }
    `);
    expect(res.status).toBe(0);
    expect(res.stdout.trim()).toMatch(/^error:/);
  });

  it("enableParallel の完了前にコレクションを使うと Error を投げる", () => {
    const res = runIsolated(`
      const { SpatialIdMap } = mem;
      const { enableParallel } = root;
      const pending = enableParallel(2);
      try {
        new SpatialIdMap();
        console.log("unexpected");
      } catch (e) {
        console.log(e instanceof Error ? "pending-error" : "other");
      }
      await pending;
    `);
    expect(res.status).toBe(0);
    expect(res.stdout.trim()).toBe("pending-error");
  });

  it("SharedArrayBuffer や crossOriginIsolated が使えない環境では false を返して単一スレッド版へフォールバックする", () => {
    const res = runIsolated(`
      const { SingleId } = spatialId;
      const { SpatialIdMap } = mem;
      const { enableParallel } = root;
      Object.defineProperty(globalThis, "crossOriginIsolated", { value: false, configurable: true });
      const ok = await enableParallel();
      const map = new SpatialIdMap([[SingleId.create(20, 0, 10, 20), 42]]);
      const entries = [...map].map(([id, v]) => id.toString() + "=" + v);
      console.log(JSON.stringify({ ok, entries }));
    `);
    expect(res.status).toBe(0);
    expect(JSON.parse(res.stdout.trim())).toEqual({
      ok: false,
      entries: ["20/0/10/20=42"],
    });
  });

  it("並列版で空間演算・JSコールバック・エラー伝播が動き、そのまま終了できる", () => {
    const res = runIsolated(`
      const { SingleId } = spatialId;
      const { Coordinate, Sphere } = geometry;
      const { SpatialIdMap, SpatialIdSet } = mem;
      const { Query } = query;
      const { enableParallel } = root;

      const first = await enableParallel(2);
      const second = await enableParallel(8);

      const sphereIds = Sphere.create(Coordinate.create(35.681, 139.766, 10), 30).coverSingleIds(20);

      const a = new SpatialIdMap([[SingleId.create(20, 0, 100, 200), 4]]);
      const b = new SpatialIdMap([[SingleId.create(20, 0, 102, 200), 4]]);
      const set = SpatialIdSet.from(a);

      const merged = Query.from(a)
        .falloffX(20, 2, "sum")
        .merge(Query.from(b).falloffX(20, 2, "max"), "max")
        .mapValues((v) => v * 10)
        .filterValues((v) => v >= 20 && v < 50)
        .toMap();

      const sumByX = [...merged].map(([id, v]) => id.toString() + "=" + v);

      let caught = "";
      try {
        Query.from(a)
          .merge(Query.from(b).mapValues(() => { throw new Error("boom"); }), "max")
          .get();
      } catch (e) {
        caught = e instanceof Error ? e.message : String(e);
      }

      console.log(JSON.stringify({
        first,
        second,
        sphereCount: sphereIds.length,
        setCount: set.count(),
        sumByX,
        caught,
      }));
    `);
    expect(res.status).toBe(0);
    expect(res.stderr).toBe("");
    const parsed = JSON.parse(res.stdout.trim());
    expect(parsed.first).toBe(true);
    expect(parsed.second).toBe(true);
    expect(parsed.sphereCount).toBeGreaterThan(0);
    expect(parsed.setCount).toBe(1);
    expect(parsed.sumByX).toEqual([
      "20/0/99/200=20",
      "20/0/100/200=40",
      "20/0/101/200=20",
      "20/0/102/200=40",
      "20/0/103/200=20",
    ]);
    expect(parsed.caught).toBe("boom");
  });
});
