import { describe, expect, it } from "vitest";
import { FlexId } from "../../spatial-id/flexId.js";
import { RangeId } from "../../spatial-id/rangeId.js";
import { SingleId } from "../../spatial-id/singleId.js";
import { SpatialIdMap } from "../mem/spatialIdMap.js";
import { SpatialIdSet } from "../mem/spatialIdSet.js";

const range = RangeId.create(4, 3, [2, 3], 1);

describe("SpatialIdIter", () => {
  it("集合では RangeId を、flexIds で FlexId を、singleIds で SingleId を返す", () => {
    const iter = new SpatialIdSet([range]).get(range);
    expect([...iter].map(String)).toEqual(["4/3/2:3/1"]);
    expect([...iter.flexIds()].map(String)).toEqual(["4/3|3/1|4/1"]);
    expect([...iter.singleIds()].map(String)).toEqual(["4/3/2/1", "4/3/3/1"]);
  });

  it("マップでは値との組で返し、singleIds では展開した各 ID に同じ値を付ける", () => {
    const iter = new SpatialIdMap([[range, "a"]]).get(range);
    expect([...iter].map(([id, v]) => [String(id), v])).toEqual([
      ["4/3/2:3/1", "a"],
    ]);
    expect([...iter.flexIds()].map(([id, v]) => [String(id), v])).toEqual([
      ["4/3|3/1|4/1", "a"],
    ]);
    expect([...iter.singleIds()].map(([id, v]) => [String(id), v])).toEqual([
      ["4/3/2/1", "a"],
      ["4/3/3/1", "a"],
    ]);
  });

  it("何度でも回せ、切り替えたイテレーターは互いに影響しない", () => {
    const iter = new SpatialIdSet([range]).get(range);
    expect([...iter]).toHaveLength(1);
    expect([...iter]).toHaveLength(1);
    const flex = iter.flexIds();
    expect(flex.next().done).toBe(false);
    expect([...iter.flexIds()]).toHaveLength(1);
  });

  it("メソッドを呼んだ時点の中身を持ち、あとの変更の影響を受けない", () => {
    const set = new SpatialIdSet([range]);
    const iter = set.get(range);
    set.clear();
    expect([...iter.singleIds()]).toHaveLength(2);
  });

  it("remove は呼んだ時点で取り除き、取り除いた部分をイテレーターで返す", () => {
    const set = new SpatialIdSet([range]);
    const removed = set.remove(range);
    expect(set.isEmpty()).toBe(true);
    expect([...removed.singleIds()]).toHaveLength(2);
  });

  it("要素がなければ空になる", () => {
    const iter = new SpatialIdSet().get(range);
    expect([...iter]).toEqual([]);
    expect([...iter.flexIds()]).toEqual([]);
    expect([...iter.singleIds()]).toEqual([]);
  });

  it("時間を持つ FlexId も同じ場所を返す", () => {
    const id = SingleId.create(4, 3, 2, 1).timeWith(1024, 7);
    const iter = new SpatialIdSet([id]).get(id);
    const [flex] = [...iter.flexIds()];
    expect(flex).toBeInstanceOf(FlexId);
    expect(flex?.toString()).toBe("4/3|4/2|4/1|25/7");
    expect([...iter.singleIds()].map(String)).toEqual([String(id)]);
  });

  it("iter は for...of と同じ中身を返す", () => {
    const map = new SpatialIdMap([[range, 1]]);
    expect([...map.iter()].map(([id]) => String(id))).toEqual(
      [...map].map(([id]) => String(id)),
    );
    expect([...map.iter().flexIds()]).toHaveLength(1);
  });
});
