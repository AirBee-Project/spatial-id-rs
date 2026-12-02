import { run } from "./scenario.mjs";

try {
  console.log(await run(process.argv[2] === "parallel"));
} catch (err) {
  console.error(err);
  process.exit(1);
}
// 並列版のワーカーが残っていても、検証が終わったら止める。
process.exit(0);
