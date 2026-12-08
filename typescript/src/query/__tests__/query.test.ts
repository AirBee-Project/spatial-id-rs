import { describe, expect, it } from "vitest";
import { SpatialIdMap as HttpSpatialIdMap } from "../../collection/http/spatialIdMap.js";
import { SpatialIdSet as HttpSpatialIdSet } from "../../collection/http/spatialIdSet.js";
import { SpatialIdMap } from "../../collection/mem/spatialIdMap.js";
import { SpatialIdSet } from "../../collection/mem/spatialIdSet.js";
import { RangeId } from "../../spatial-id/rangeId.js";
import { SingleId } from "../../spatial-id/singleId.js";
import { Query, type ReadAsync } from "../query.js";

/** z=20 の f=0、y=0 の行の、x 番目の ID。 */
function at(x: number): SingleId {
  return SingleId.create(20, 0, x, 0);
}

/** z=20 の f=0、y=0 の行から、`x -> value` の対応を取り出す。 */
function row<V>(entries: Iterable<[RangeId, V]>): Map<number, V> {
  const out = new Map<number, V>();
  for (const [id, value] of entries) {
    for (const single of id.singleIds()) {
      if (single.z === 20 && single.f === 0 && single.y === 0) {
        out.set(single.x, value);
      }
    }
  }
  return new Map([...out].sort(([a], [b]) => a - b));
}

/** 分け方によらず比べられるよう、SingleId の文字列に展開して並べる。 */
function ids(entries: Iterable<[RangeId, unknown] | RangeId>): string[] {
  return [...entries]
    .flatMap((e) => [...(Array.isArray(e) ? e[0] : e).singleIds()].map(String))
    .sort();
}

function mapOf(entries: [number, number][]): SpatialIdMap<number> {
  return new SpatialIdMap(entries.map(([x, v]) => [at(x), v]));
}

describe("Query の単項演算", () => {
  it("shiftX は X 方向へ平行移動する", () => {
    const out = Query.from(mapOf([[100, 4]]))
      .shiftX(20, 3)
      .get();
    expect(row(out)).toEqual(new Map([[103, 4]]));
  });

  it("shiftFxy は shiftF、shiftX、shiftY を続けたものと同じ", () => {
    const map = new SpatialIdMap<number>([
      [SingleId.create(6, 3, 10, 20), 1],
      [RangeId.create(5, [-2, 1], [0, 3], 7), 2],
    ]);
    const fused = Query.from(map).shiftFxy(6, 2, 5, -1).get();
    const chained = Query.from(map)
      .shiftF(6, 2)
      .shiftX(6, 5)
      .shiftY(6, -1)
      .get();
    expect(ids(fused)).toEqual(ids(chained));
  });

  it("falloffX は距離に比例して値を減らす", () => {
    const out = Query.from(mapOf([[100, 4]]))
      .falloffX(20, 2, "sum")
      .get();
    expect(row(out)).toEqual(
      new Map([
        [98, 0],
        [99, 2],
        [100, 4],
        [101, 2],
        [102, 0],
      ]),
    );
  });

  it("falloffX は重なる値を policy でまとめる", () => {
    const map = mapOf([
      [100, 4],
      [102, 4],
    ]);
    expect(row(Query.from(map).falloffX(20, 2, "sum").get()).get(101)).toBe(4);
    expect(row(Query.from(map).falloffX(20, 2, "max").get()).get(101)).toBe(2);
  });

  it("falloffX は direction で片側にだけ広げる", () => {
    const out = Query.from(mapOf([[100, 4]]))
      .falloffX(20, 2, "sum", { direction: "upper" })
      .get();
    expect([...row(out).keys()]).toEqual([100, 101, 102]);
  });

  it("zoomOutFxy は子の値を policy でまとめる", () => {
    const children = [
      [0, 0, 0, 10],
      [0, 0, 1, 20],
      [0, 1, 0, 30],
      [0, 1, 1, 40],
      [1, 0, 0, 50],
      [1, 0, 1, 60],
      [1, 1, 0, 70],
      [1, 1, 1, 80],
    ] as const;
    const map = new SpatialIdMap<number>(
      children.map(([f, x, y, v]) => [SingleId.create(20, f, x, y), v]),
    );
    const parent = SingleId.create(19, 0, 0, 0);
    expect(
      [
        ...Query.from(map).zoomOutFxy(19, "average").toMap().get(parent),
      ][0]?.[1],
    ).toBe(45);
    expect(
      [...Query.from(map).zoomOutFxy(19, "max").toMap().get(parent)][0]?.[1],
    ).toBe(80);
  });

  it("zoomOutFxy は数値でない値も overwrite でまとめられる", () => {
    const map = new SpatialIdMap<string>([[SingleId.create(20, 0, 0, 0), "a"]]);
    const out = Query.from(map).zoomOutFxy(19, "overwrite").get();
    expect([...out].map(([id, v]) => [String(id), v])).toEqual([
      ["19/0/0/0", "a"],
    ]);
  });

  it("extrudeX は X の範囲へ引き延ばす", () => {
    const out = Query.from(mapOf([[100, 4]]))
      .extrudeX(20, 100, 102, "overwrite")
      .get();
    expect(row(out)).toEqual(
      new Map([
        [100, 4],
        [101, 4],
        [102, 4],
      ]),
    );
  });
});

describe("Query の値の変換", () => {
  it("mapValues は値を別の型へ写す", () => {
    const out = Query.from(mapOf([[0, 1]]))
      .mapValues((v) => `v${v}`)
      .get();
    expect([...row(out).values()]).toEqual(["v1"]);
  });

  it("filterMapValues は undefined を返した要素を取り除く", () => {
    const out = Query.from(
      mapOf([
        [0, 1],
        [1, 15],
      ]),
    )
      .filterMapValues((v) => (v > 10 ? String(v) : undefined))
      .get();
    expect(row(out)).toEqual(new Map([[1, "15"]]));
  });

  it("filter と map は FlexId を受け取る", () => {
    const map = mapOf([
      [0, 1],
      [1, 2],
    ]);
    const kept = Query.from(map)
      .filter((id) => id.xIndex === 1)
      .get();
    expect(row(kept)).toEqual(new Map([[1, 2]]));
    const mapped = Query.from(map)
      .map((id, v) => id.xIndex * 10 + v)
      .get();
    expect(row(mapped)).toEqual(
      new Map([
        [0, 1],
        [1, 12],
      ]),
    );
  });

  it("写した値に数値の演算を続けられる", () => {
    const out = Query.from(new SpatialIdMap<string>([[at(100), "4"]]))
      .mapValues(Number)
      .falloffX(20, 2, "sum")
      .get();
    expect(row(out).get(99)).toBe(2);
  });
});

describe("Query の二項演算", () => {
  const a = mapOf([
    [100, 7],
    [101, 3],
  ]);
  const b = mapOf([
    [101, 4],
    [102, 5],
  ]);

  it("merge は重なる部分を policy でまとめ、片側だけの部分を残す", () => {
    expect(row(Query.from(a).merge(Query.from(b), "sum").get())).toEqual(
      new Map([
        [100, 7],
        [101, 7],
        [102, 5],
      ]),
    );
  });

  it("merge にはコレクションをそのまま渡せる", () => {
    expect(row(Query.from(a).merge(b, "keepExisting").get()).get(101)).toBe(3);
  });

  it("intersection と difference は値の型が異なる相手を受け付ける", () => {
    const set = new SpatialIdSet([at(101), at(102)]);
    expect(row(Query.from(a).intersection(set).get())).toEqual(
      new Map([[101, 3]]),
    );
    expect(row(Query.from(a).difference(set).get())).toEqual(
      new Map([[100, 7]]),
    );
    const names = new SpatialIdMap<string>([[at(100), "x"]]);
    expect(row(Query.from(a).difference(names).get())).toEqual(
      new Map([[101, 3]]),
    );
  });
});

describe("Query の評価", () => {
  const map = mapOf([
    [100, 1],
    [101, 2],
  ]);

  it("同じ Query を何度でも評価し、分岐できる", () => {
    const base = Query.from(map).shiftX(20, 1);
    expect(row(base.get())).toEqual(row(base.get()));
    expect([...row(base.shiftX(20, 1).get()).keys()]).toEqual([102, 103]);
    expect([...row(base.get()).keys()]).toEqual([101, 102]);
  });

  it("入力のコレクションは評価した時点の中身を使う", () => {
    const source = mapOf([[0, 1]]);
    const query = Query.from(source);
    source.insert(at(1), 2);
    expect([...row(query.get()).keys()]).toEqual([0, 1]);
  });

  it("get は targets で切り取り、getOverlapping は切り取らない", () => {
    const wide = new SpatialIdMap<number>([
      [RangeId.create(20, 0, [0, 3], 0), 1],
    ]);
    expect(ids(Query.from(wide).get(at(1)))).toEqual(["20/0/1/0"]);
    expect(ids(Query.from(wide).getOverlapping(at(1)))).toEqual(
      ids(Query.from(wide).get()),
    );
    expect(ids(Query.from(wide).get([at(0), at(3)]))).toEqual([
      "20/0/0/0",
      "20/0/3/0",
    ]);
  });

  it("toSet は値を捨てた集合を返す", () => {
    expect(ids(Query.from(map).toSet())).toEqual(ids(Query.from(map).get()));
  });

  it("SpatialIdSet の Query の値は undefined", () => {
    const out = Query.from(new SpatialIdSet([at(0)]))
      .shiftX(20, 1)
      .get();
    expect([...out].map(([id, v]) => [String(id), v])).toEqual([
      ["20/0/1/0", undefined],
    ]);
  });

  it("validate は不正なパラメーターで例外を投げる", () => {
    expect(() => Query.from(map).shiftX(31, 1).validate()).toThrow();
    expect(() => Query.from(map).shiftX(20, 1).validate()).not.toThrow();
  });

  it("数値の演算で、安全な整数でない値は TypeError を投げる", () => {
    const halves = mapOf([[0, 1.5]]);
    expect(() => Query.from(halves).falloffX(20, 2, "sum").get()).toThrow(
      TypeError,
    );
  });

  it("コールバックが投げた例外をそのまま投げ、以降の要素を評価しない", () => {
    const error = new Error("boom");
    const visited: number[] = [];
    const many = mapOf([
      [0, 1],
      [1, 2],
      [2, 3],
    ]);
    expect(() =>
      Query.from(many)
        .mapValues((v) => {
          visited.push(v);
          if (v === 1) throw error;
          return v;
        })
        .get(),
    ).toThrow(error);
    expect(visited).toEqual([1]);
  });

  it("安全な整数でない値に出会った時点で評価を打ち切る", () => {
    const visited: number[] = [];
    const mixed = mapOf([
      [0, 1.5],
      [1, 2],
      [2, 3],
    ]);
    expect(() =>
      Query.from(mixed)
        .mapValues((v) => {
          visited.push(v);
          return v;
        })
        .falloffX(20, 1, "max")
        .get(),
    ).toThrow(TypeError);
    expect(visited).toEqual([1.5]);
  });

  it("map や filterMap がプリミティブ以外を返すと TypeError で評価を打ち切る", () => {
    const visited: number[] = [];
    const many = mapOf([
      [0, 1],
      [1, 2],
      [2, 3],
    ]);
    expect(() =>
      Query.from(many)
        // @ts-expect-error オブジェクトは返せない
        .mapValues((v) => {
          visited.push(v);
          return { v };
        })
        .get(),
    ).toThrow(TypeError);
    expect(visited).toEqual([1]);

    visited.length = 0;
    expect(() =>
      Query.from(many)
        // @ts-expect-error bigint は返せない
        .filterMapValues((v) => {
          visited.push(v);
          if (v === 1) return undefined;
          return 1n;
        })
        .get(),
    ).toThrow(TypeError);
    expect(visited).toEqual([1, 2]);
  });

  it("数値演算の結果が安全な整数を超えると RangeError で評価を打ち切る", () => {
    const parent = new SpatialIdMap<number>([
      [SingleId.create(20, 0, 0, 0), Number.MAX_SAFE_INTEGER],
      [SingleId.create(20, 0, 0, 1), 1],
    ]);
    expect(() => Query.from(parent).zoomOutFxy(19, "sum").get()).toThrow(
      RangeError,
    );
  });

  it("解放したコレクションの Query は評価で例外を投げる", () => {
    const source = mapOf([[0, 1]]);
    const query = Query.from(source);
    source[Symbol.dispose]();
    expect(() => query.get()).toThrow();
  });
});

describe("コレクションの query()", () => {
  it("SpatialIdMap の query() は Query.from と同じ結果になる", () => {
    const map = mapOf([
      [100, 4],
      [101, 7],
    ]);
    expect(row(map.query().shiftX(20, 3).get())).toEqual(
      row(Query.from(map).shiftX(20, 3).get()),
    );
  });

  it("SpatialIdSet の query() は値を undefined にする", () => {
    const set = new SpatialIdSet([at(100)]);
    const out: Query<undefined> = set.query();
    expect(row(out.get())).toEqual(new Map([[100, undefined]]));
  });

  it("HTTP のコレクションにも query() があり、ReadAsync の Query を返す", () => {
    // 評価しないので、型の検査だけを確かめる
    const fromMap = (m: HttpSpatialIdMap<number>): Query<number, ReadAsync> =>
      m.query();
    const fromSet = (s: HttpSpatialIdSet): Query<undefined, ReadAsync> =>
      s.query();
    expect([fromMap, fromSet]).toHaveLength(2);
    expect(HttpSpatialIdMap.prototype.query).toBeTypeOf("function");
    expect(HttpSpatialIdSet.prototype.query).toBeTypeOf("function");
  });
});

describe("Query の型", () => {
  it("値が数値でない Query には、数値の演算と規則を使えない", () => {
    // 評価しないので、型の検査だけを確かめる
    const names = Query.from(new SpatialIdMap<string>());
    // @ts-expect-error 数値の規則は数値の Query でだけ使える
    names.zoomOutFxy(19, "sum");
    // @ts-expect-error 減衰は数値の Query でだけ使える
    names.falloffX(20, 1, "max");
    names.zoomOutFxy(19, "keepExisting");
  });

  it("SpatialIdMap と Query の値型はプリミティブに限られる", () => {
    // @ts-expect-error オブジェクト型は SpatialIdMap の値にできない
    () => new SpatialIdMap<{ a: number }>();
    const names = Query.from(new SpatialIdMap<string>());
    // @ts-expect-error mapValues でオブジェクトは返せない
    names.mapValues((s) => ({ s }));
    // @ts-expect-error filterMap で bigint は返せない
    names.filterMap(() => 1n);
  });
});

describe("Query の CEL 式", () => {
  it("filterValuesExpr は条件を満たす値だけを残す", () => {
    const map = mapOf([
      [10, 1],
      [11, 15],
      [12, 30],
    ]);
    const out = map.query().filterValuesExpr("value >= 15").get();
    expect(row(out)).toEqual(
      new Map([
        [11, 15],
        [12, 30],
      ]),
    );
  });

  it("mapValuesExpr は条件分岐で別の型へ写せる", () => {
    const map = mapOf([
      [10, 1],
      [11, 15],
      [12, 30],
    ]);
    const out = map
      .query()
      .mapValuesExpr<string>(
        "value >= 20 ? 'high' : (value >= 10 ? 'mid' : 'low')",
      )
      .get();
    expect(row(out)).toEqual(
      new Map([
        [10, "low"],
        [11, "mid"],
        [12, "high"],
      ]),
    );
  });

  it("filterMapValuesExpr は null を取り除き残りを写す", () => {
    const map = mapOf([
      [10, 1],
      [11, 15],
      [12, 30],
    ]);
    const out = map
      .query()
      .filterMapValuesExpr<number>("value > 10 ? value * 2 : null")
      .get();
    expect(row(out)).toEqual(
      new Map([
        [11, 30],
        [12, 60],
      ]),
    );
  });

  it("構文エラーは validate と評価時に例外を投げる", () => {
    const map = mapOf([[10, 1]]);
    const query = map.query().filterValuesExpr("value >=");
    expect(() => query.validate()).toThrow();
    expect(() => query.get()).toThrow();
  });

  it("filterValuesExpr が真偽値以外を返すと例外を投げる", () => {
    const map = mapOf([[10, 1]]);
    expect(() => map.query().filterValuesExpr("value + 1").get()).toThrow();
  });

  it("mapValuesExpr がプリミティブ以外を返すと例外を投げる", () => {
    const map = mapOf([[10, 1]]);
    expect(() => map.query().mapValuesExpr("[value]").get()).toThrow();
  });
});
