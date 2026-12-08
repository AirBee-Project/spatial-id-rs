// Wasm の生成、tsup、型宣言の出力、CJS 用の型ツリーの複製を順に実行する。

import fs from "node:fs";
import path from "node:path";
import { build } from "tsup";

const root = path.join(import.meta.dirname, "..");
process.chdir(root);

function run(cmd: string[]): void {
  const result = Bun.spawnSync(cmd, {
    stdio: ["inherit", "inherit", "inherit"],
  });
  if (!result.success) {
    throw new Error(`failed: ${cmd.join(" ")}`);
  }
}

run(["bun", "scripts/generate.ts", ...process.argv.slice(2)]);

await build({
  entry: {
    index: "src/index.ts",
    "spatial-id/index": "src/spatial-id/index.ts",
    "time/index": "src/time/index.ts",
    "geometry/index": "src/geometry/index.ts",
    "collection/index": "src/collection/index.ts",
    "collection/mem/index": "src/collection/mem/index.ts",
    "collection/http/index": "src/collection/http/index.ts",
    "query/index": "src/query/index.ts",
  },
  format: ["esm", "cjs"],
  // サブパスごとにクラスを複製すると、別のサブパスから渡した値が instanceof で判定できなくなる。
  // CJS は既定では分割しないので、共通部分を1つのチャンクにまとめさせる。
  splitting: true,
  dts: false,
  sourcemap: true,
  clean: true,
});

run(["bun", "x", "tsc", "--project", "tsconfig.build.json"]);

const dist = path.resolve("dist");
const cjsDir = path.join(dist, "cjs");

// ルートの `"type": "module"` 配下にある `.d.ts` は ESM として解釈されるため、
// CJS 利用者 (`module: node16`) がそれを参照すると TS1479 になる。
// 同じ宣言を `"type": "commonjs"` のディレクトリへ複製し、CJS 用の型ツリーにする。
for (const file of fs.readdirSync(dist, { recursive: true }) as string[]) {
  if (!file.endsWith(".d.ts") || file.startsWith(`cjs${path.sep}`)) continue;
  const dest = path.join(cjsDir, file);
  fs.mkdirSync(path.dirname(dest), { recursive: true });
  fs.copyFileSync(path.join(dist, file), dest);
}
fs.writeFileSync(
  path.join(cjsDir, "package.json"),
  `${JSON.stringify({ type: "commonjs" })}\n`,
);

// npm pack で同梱するため、リポジトリルートの文書をパッケージ直下へ複製する。
const repoRoot = path.join(root, "..");
for (const file of ["README.md", "LICENSE", "PATENTS"]) {
  fs.copyFileSync(path.join(repoRoot, file), path.join(root, file));
}
