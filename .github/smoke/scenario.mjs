// 公開物（tarball）を利用者として読み込み、SingleId・collection・query を通しで使う。
// 単一スレッド版と並列版が、同じ期待値になることを確かめる。
import { enableParallel } from "@airbee-project/spatial-id/collection";
import { SpatialIdMap } from "@airbee-project/spatial-id/collection/mem";
import { Query } from "@airbee-project/spatial-id/query";
import { SingleId } from "@airbee-project/spatial-id/spatial-id";

const EXPECTED = {
  id: "5/3/2/10",
  get: "20/0/100/200=10",
  falloff:
    "20/0/100/200=10,20/0/101/200=5,20/0/102/200=0,20/0/98/200=0,20/0/99/200=5",
};

export async function run(parallel) {
  // 単一スレッド版の初期化後は切り替えられないので、コレクションを作る前に呼ぶ。
  if (parallel && !(await enableParallel(2))) {
    throw new Error("enableParallel() returned false");
  }

  const id = SingleId.create(20, 0, 100, 200);
  const map = new SpatialIdMap([[id, 10]]);
  const actual = {
    id: SingleId.create(5, 3, 2, 10).toString(),
    get: [...Query.from(map).get(id)].map(([r, v]) => `${r}=${v}`).join(","),
    falloff: [...Query.from(map).falloffX(20, 2, "sum").get()]
      .map(([r, v]) => `${r}=${v}`)
      .sort()
      .join(","),
  };

  if (JSON.stringify(actual) !== JSON.stringify(EXPECTED)) {
    throw new Error(`unexpected result: ${JSON.stringify(actual)}`);
  }
  return `${parallel ? "parallel" : "single"}: ${JSON.stringify(actual)}`;
}
