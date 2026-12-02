// scenario.mjs と同じ内容を、CJS の入口（dist/*.cjs）経由で実行する。
const { enableParallel } = require("@airbee-project/spatial-id/collection");
const { SpatialIdMap } = require("@airbee-project/spatial-id/collection/mem");
const { Query } = require("@airbee-project/spatial-id/query");
const { SingleId } = require("@airbee-project/spatial-id/spatial-id");

const EXPECTED = {
  id: "5/3/2/10",
  get: "20/0/100/200=10",
  falloff:
    "20/0/100/200=10,20/0/101/200=5,20/0/102/200=0,20/0/98/200=0,20/0/99/200=5",
};

async function run(parallel) {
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

run(process.argv[2] === "parallel").then(
  (out) => {
    console.log(out);
    // 並列版のワーカーが残っていても、検証が終わったら止める。
    process.exit(0);
  },
  (err) => {
    console.error(err);
    process.exit(1);
  },
);
