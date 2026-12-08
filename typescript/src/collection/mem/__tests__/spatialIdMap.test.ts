import { describe, expect, it } from "vitest";
import { FlexId } from "../../../spatial-id/flexId.js";
import { RangeId } from "../../../spatial-id/rangeId.js";
import { SingleId } from "../../../spatial-id/singleId.js";
import { AllowedIntervals } from "../../../time/allowedIntervals.js";
import { Interval } from "../../../time/interval.js";
import { SpatialIdMap, type SpatialIdValue } from "../spatialIdMap.js";
import { SpatialIdSet } from "../spatialIdSet.js";

const first = SingleId.create(4, 3, 2, 1);
const second = SingleId.create(4, 3, 2, 2);

/** 分け方によらず比べられるよう、SingleId の文字列と値の組に展開して並べる。 */
function singles<V>(entries: Iterable<[RangeId, V]>): [string, V][] {
  return [...entries]
    .flatMap(([id, value]) =>
      [...id.singleIds()].map((s): [string, V] => [s.toString(), value]),
    )
    .sort(([a], [b]) => a.localeCompare(b));
}

describe("SpatialIdMap の挿入と取得", () => {
  it("同じ場所に挿入すると値を上書きする", () => {
    const map = new SpatialIdMap<number>();
    map.insert(first, 10);
    map.insert(first, 20);
    expect(singles(map.get(first))).toEqual([["4/3/2/1", 20]]);
    expect(singles(map)).toEqual([["4/3/2/1", 20]]);
  });

  it("get は重なる部分を切り取って値と返す", () => {
    const map = new SpatialIdMap([[RangeId.create(4, 3, [2, 3], 1), "a"]]);
    expect(singles(map.get(SingleId.create(4, 3, 3, 1)))).toEqual([
      ["4/3/3/1", "a"],
    ]);
    expect([...map.get(SingleId.create(4, 3, 4, 1))]).toEqual([]);
  });

  it("値をそのまま保持でき、undefined も消えない", () => {
    const cases: SpatialIdValue[] = [
      10,
      -Number.MAX_SAFE_INTEGER,
      Number.MAX_SAFE_INTEGER,
      "a",
      true,
      false,
      undefined,
    ];
    for (const value of cases) {
      const map = new SpatialIdMap<SpatialIdValue>([[first, value]]);
      expect(singles(map.get(first))).toEqual([["4/3/2/1", value]]);
    }
  });

  it("安全な整数でない数値と null を挿入すると TypeError を投げる", () => {
    const map = new SpatialIdMap<SpatialIdValue>();
    for (const value of [
      1.5,
      Number.NaN,
      Number.POSITIVE_INFINITY,
      Number.MAX_SAFE_INTEGER + 1,
    ]) {
      expect(() => map.insert(first, value)).toThrow(TypeError);
    }
    // @ts-expect-error null は挿入できない
    expect(() => map.insert(first, null)).toThrow(TypeError);
    expect(map.isEmpty()).toBe(true);
  });

  it("プリミティブ以外の値を挿入すると TypeError を投げる", () => {
    const map = new SpatialIdMap<SpatialIdValue>();
    // @ts-expect-error オブジェクトは挿入できない
    expect(() => map.insert(first, { name: "a" })).toThrow(TypeError);
    // @ts-expect-error bigint は挿入できない
    expect(() => map.insert(first, 1n)).toThrow(TypeError);
    // @ts-expect-error symbol は挿入できない
    expect(() => map.insert(first, Symbol("s"))).toThrow(TypeError);
    // @ts-expect-error 関数は挿入できない
    expect(() => map.insert(first, () => {})).toThrow(TypeError);
  });

  it("remove は重なる部分を取り除いて値と返す", () => {
    const map = new SpatialIdMap([
      [first, 10],
      [second, 20],
    ]);
    expect(singles(map.remove(first))).toEqual([["4/3/2/1", 10]]);
    expect([...map.get(first)]).toEqual([]);
    expect(singles(map)).toEqual([["4/3/2/2", 20]]);
    expect(map.count()).toBe([...map].length);
  });

  it("clear で空になる", () => {
    const map = new SpatialIdMap([[first, 10]]);
    expect(map.isEmpty()).toBe(false);
    map.clear();
    expect(map.isEmpty()).toBe(true);
  });
});

describe("SpatialIdMap の FlexId で返すメソッド", () => {
  const flex = FlexId.create(5, 3, 2, 3, 10, 1);

  it("挿入した FlexId と値をそのまま返す", () => {
    const map = new SpatialIdMap([[flex, "a"]]);
    const entries = [...map.iter().flexIds()];
    expect(entries).toHaveLength(1);
    expect(entries[0]?.[0].equals(flex)).toBe(true);
    expect(entries[0]?.[1]).toBe("a");
  });

  it("getFlexIds は重なる部分を FlexId と値で返す", () => {
    const map = new SpatialIdMap([[RangeId.create(4, 3, [2, 3], 1), 10]]);
    expect(
      [...map.get(SingleId.create(4, 3, 3, 1)).flexIds()].map(([id, v]) => [
        id.toString(),
        v,
      ]),
    ).toEqual([["4/3|4/3|4/1", 10]]);
  });

  it("removeFlexIds は取り除いた部分を FlexId と値で返す", () => {
    const map = new SpatialIdMap([
      [first, 10],
      [second, 20],
    ]);
    expect(
      [...map.remove(first).flexIds()].map(([id, v]) => [id.toString(), v]),
    ).toEqual([["4/3|4/2|4/1", 10]]);
    expect(singles(map)).toEqual([["4/3/2/2", 20]]);
  });
});

describe("SpatialIdMap の演算", () => {
  const lhs = new SpatialIdMap([[first, 1]]);
  const rhs = new SpatialIdMap([
    [first, "x"],
    [second, "y"],
  ]);

  it("和は、両方に値がある場所でこのマップの値を使う", () => {
    expect(singles(lhs.union(rhs))).toEqual([
      ["4/3/2/1", 1],
      ["4/3/2/2", "y"],
    ]);
  });

  it("積は、両方に値がある場所だけをこのマップの値で残す", () => {
    expect(singles(rhs.intersection(lhs))).toEqual([["4/3/2/1", "x"]]);
  });

  it("差は、相手に値がある場所を取り除く", () => {
    expect(singles(rhs.difference(lhs))).toEqual([["4/3/2/2", "y"]]);
  });
});

describe("SpatialIdMap の解放", () => {
  it("2回解放してもよい", () => {
    const map = new SpatialIdMap();
    map[Symbol.dispose]();
    expect(() => map[Symbol.dispose]()).not.toThrow();
  });

  it("using で解放できる", () => {
    let outer: SpatialIdMap<number> | undefined;
    {
      using map = new SpatialIdMap<number>();
      outer = map;
    }
    expect(() => outer.count()).toThrow();
  });

  it("解放したマップを演算に渡すと例外を投げ、呼び出し元はそのまま使える", () => {
    const map = new SpatialIdMap<string>([[SingleId.create(4, 3, 2, 1), "x"]]);
    const freed = new SpatialIdMap();
    freed[Symbol.dispose]();
    expect(() => map.union(freed)).toThrow();
    expect(() => map.intersection(freed)).toThrow();
    expect(() => map.difference(freed)).toThrow();
    map.insert(SingleId.create(4, 3, 2, 2), "y");
    expect(singles(map)).toEqual([
      ["4/3/2/1", "x"],
      ["4/3/2/2", "y"],
    ]);
    expect(() => map[Symbol.dispose]()).not.toThrow();
  });
});

describe("SpatialIdMap.create", () => {
  it("new と同じマップを作る", () => {
    const entries: [SingleId, number][] = [
      [first, 10],
      [second, 20],
    ];
    expect(singles(SpatialIdMap.create(entries))).toEqual(
      singles(new SpatialIdMap(entries)),
    );
    expect(SpatialIdMap.create<number>().isEmpty()).toBe(true);
  });
});

describe("SpatialIdMap の値の比べ方", () => {
  // 4/2:3/2:3/2:3 の8つの子は、同じ値ならズーム3の1つにまとまる
  const children: SingleId[] = [];
  for (const f of [2, 3])
    for (const x of [2, 3])
      for (const y of [2, 3]) children.push(SingleId.create(4, f, x, y));
  const countWith = (value: () => SpatialIdValue) =>
    new SpatialIdMap(children.map((id) => [id, value()])).count();

  it("=== で等しい値はまとめる", () => {
    expect(countWith(() => 1)).toBe(1);
    expect(countWith(() => "a")).toBe(1);
    expect(countWith(() => true)).toBe(1);
    expect(countWith(() => undefined)).toBe(1);
  });

  it("-0 と 0 は等しいのでまとめる", () => {
    let n = 0;
    expect(countWith(() => (n++ % 2 === 0 ? -0 : 0))).toBe(1);
  });

  it("異なる値や型はまとめない", () => {
    const checker = (even: SpatialIdValue, odd: SpatialIdValue) =>
      new SpatialIdMap<SpatialIdValue>(
        children.map((id) => [id, (id.f + id.x + id.y) % 2 === 0 ? even : odd]),
      ).count();
    expect(checker(1, "1")).toBe(8);
    expect(checker(0, undefined)).toBe(8);
    expect(checker(0, false)).toBe(8);
  });
});

describe("SpatialIdMap の切り取らない取得と削除", () => {
  const range = RangeId.create(4, 3, [2, 3], 1);
  const target = SingleId.create(4, 3, 3, 1);

  it("getOverlapping は重なる ID を切り取らずに値と返す", () => {
    const map = new SpatialIdMap([[range, "a"]]);
    expect(singles(map.getOverlapping(target))).toEqual([
      ["4/3/2/1", "a"],
      ["4/3/3/1", "a"],
    ]);
    expect(
      [...map.getOverlapping(target).flexIds()].map(([id, v]) => [
        id.toString(),
        v,
      ]),
    ).toEqual([["4/3|3/1|4/1", "a"]]);
  });

  it("removeOverlapping は重なる ID を切り取らずに取り除いて値と返す", () => {
    const map = new SpatialIdMap([
      [range, "a"],
      [SingleId.create(4, 4, 4, 4), "b"],
    ]);
    expect(singles(map.removeOverlapping(target))).toEqual([
      ["4/3/2/1", "a"],
      ["4/3/3/1", "a"],
    ]);
    expect(singles(map)).toEqual([["4/4/4/4", "b"]]);
  });

  it("removeOverlappingFlexIds は取り除いた ID を FlexId と値で返す", () => {
    const map = new SpatialIdMap([[range, 1]]);
    expect(
      [...map.removeOverlapping(target).flexIds()].map(([id, v]) => [
        id.toString(),
        v,
      ]),
    ).toEqual([["4/3|3/1|4/1", 1]]);
    expect(map.isEmpty()).toBe(true);
  });
});

describe("SpatialIdMap の面で接する ID", () => {
  it("面で接する ID を値と返す", () => {
    const map = new SpatialIdMap([
      [SingleId.create(4, 3, 2, 1), "x"],
      [SingleId.create(4, 4, 1, 1), "f"],
      [SingleId.create(4, 3, 5, 1), "far"],
    ]);
    const target = SingleId.create(4, 3, 1, 1);
    expect(singles(map.spatialFaceNeighbors(target))).toEqual([
      ["4/3/2/1", "x"],
      ["4/4/1/1", "f"],
    ]);
    expect([...map.spatialFaceNeighbors(target).flexIds()]).toHaveLength(2);
  });
});

describe("SpatialIdMap の時間方向の読み出し", () => {
  const id = SingleId.create(12, 0, 3638, 1614);

  it("同じ値の時間をつなげ、違う値は分ける", () => {
    const map = new SpatialIdMap([
      [id.timeWith(Interval.HOUR, 0), 1],
      [id.timeWith(Interval.HOUR, 1), 1],
      [id.timeWith(Interval.HOUR, 2), 2],
    ]);
    const ranges = map
      .reconstructedTimeRanges(AllowedIntervals.calendar())
      .map(([r, v]) => [r.toString(), v]);
    expect(ranges).toContainEqual(["12/0/3638/1614_3600/0:1", 1]);
    expect(ranges).toContainEqual(["12/0/3638/1614_3600/2", 2]);
    expect(ranges).toHaveLength(2);
  });

  it("flatSingleIds は SingleId と値に展開する", () => {
    const map = new SpatialIdMap([
      [id.timeWith(Interval.HOUR, 0), "a"],
      [id.timeWith(Interval.HOUR, 1), "a"],
    ]);
    const entries = map.flatSingleIds(AllowedIntervals.calendar());
    expect(entries.map(([s, v]) => [s.toString(), v])).toEqual([
      ["12/0/3638/1614_3600/0", "a"],
      ["12/0/3638/1614_3600/1", "a"],
    ]);
    expect(entries[0]?.[0]).toBeInstanceOf(SingleId);
    expect(map.flatSingleIds().map(([s]) => s.toString())).toEqual([
      "12/0/3638/1614_7200/0",
    ]);
  });
});

describe("SpatialIdMap.from", () => {
  it("集合の各場所に undefined を入れたマップを作る", () => {
    const set = new SpatialIdSet([first, second]);
    const map = SpatialIdMap.from(set);
    expect(singles(map)).toEqual([
      ["4/3/2/1", undefined],
      ["4/3/2/2", undefined],
    ]);
    expect(set.count()).toBe(2);
    expect(SpatialIdSet.from(map).count()).toBe(2);
  });

  it("空の集合からは空のマップを作る", () => {
    const set = new SpatialIdSet();
    expect(SpatialIdMap.from(set).isEmpty()).toBe(true);
  });

  it("解放した集合を渡すと例外を投げる", () => {
    const set = new SpatialIdSet();
    set[Symbol.dispose]();
    expect(() => SpatialIdMap.from(set)).toThrow();
  });
});
