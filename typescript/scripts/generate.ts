// リポジトリ内の Rust crate から Wasm（単一スレッド版・並列版）の生成コードを作る。
// `build.ts` から呼ぶので、直接は実行しない。

import { readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const target = "wasm32-unknown-unknown";

async function run(cmd: string[], cwd = root): Promise<string> {
  const proc = Bun.spawn(cmd, { cwd, stderr: "inherit" });
  const stdout = await new Response(proc.stdout).text();
  if ((await proc.exited) !== 0) {
    throw new Error(`failed: ${cmd.join(" ")}`);
  }
  return stdout;
}

function has(cmd: string): boolean {
  return Bun.which(cmd) !== null;
}

type Package = { name: string; version: string; manifest_path: string };

async function metadata(crateDir: string): Promise<Package[]> {
  const { packages } = JSON.parse(
    await run(["cargo", "metadata", "--format-version", "1"], crateDir),
  ) as { packages: Package[] };
  return packages;
}

function find(packages: Package[], name: string): Package {
  const found = packages.find((p) => p.name === name);
  if (!found) throw new Error(`${name} is not in cargo metadata`);
  return found;
}

interface BuildOptions {
  packages: Package[];
  crateDir: string;
  crate: string;
  outDir: string;
  outName: string;
  profile: "release" | "parallel";
  toolchain?: string;
  extraCargoArgs?: string[];
  parallel?: boolean;
}

async function buildWasm(opts: BuildOptions): Promise<void> {
  const {
    packages,
    crateDir,
    crate,
    outDir,
    outName,
    profile,
    toolchain,
    extraCargoArgs = [],
    parallel = false,
  } = opts;

  const bindgenVersion = find(packages, "wasm-bindgen").version;
  const cliVersion = has("wasm-bindgen")
    ? (await run(["wasm-bindgen", "--version"])).trim().split(" ")[1]
    : undefined;
  if (cliVersion !== bindgenVersion) {
    throw new Error(
      `wasm-bindgen ${bindgenVersion} is required (found ${cliVersion ?? "none"}): cargo install wasm-bindgen-cli --version ${bindgenVersion}`,
    );
  }

  const cargoPrefix = toolchain ? ["cargo", `+${toolchain}`] : ["cargo"];
  await run(
    [
      ...cargoPrefix,
      "build",
      "--profile",
      profile,
      "--target",
      target,
      ...extraCargoArgs,
    ],
    crateDir,
  );

  rmSync(outDir, { recursive: true, force: true });
  // 既定の読み込み先（import.meta.url 基準）を使わないので、CJS に変換しても壊れない。
  await run(
    [
      "wasm-bindgen",
      "--target",
      "web",
      "--omit-default-module-path",
      // 関数名の一覧は実行に使わず、Wasm の半分ほどを占める
      "--remove-name-section",
      "--remove-producers-section",
      "--out-dir",
      outDir,
      "--out-name",
      outName,
      join(crateDir, "target", target, profile, `${crate}.wasm`),
    ],
    crateDir,
  );

  const wasmPath = join(outDir, `${outName}_bg.wasm`);
  if (has("wasm-opt")) {
    // --all-features を付けると、binaryen 133 は Bun（JavaScriptCore）が読めない import の形式で書き出す。
    // 付けなければ、Rust が書いた target_features の範囲で最適化する。
    // 速度を優先して -O3 にする。-Oz は小さくなるが、遅くなる最適化も含む。
    await run(["wasm-opt", "-O3", wasmPath, "-o", wasmPath]);
  } else if (process.env.CI) {
    throw new Error("wasm-opt is required in CI");
  } else {
    console.warn("wasm-opt is not found; skipped optimization");
  }

  rmSync(join(outDir, `${outName}_bg.wasm.d.ts`));
  writeFileSync(
    join(outDir, `${outName}_bg.base64.ts`),
    `const wasmBase64: string = "${readFileSync(wasmPath).toString("base64")}";\nexport default wasmBase64;\n`,
  );
  // base64 だけを読み込むので、.wasm は残さない。
  rmSync(wasmPath);

  if (parallel) rewriteParallelWorker(join(outDir, `${outName}.js`), outDir);
}

/**
 * `wasm-bindgen-rayon` が出力するスニペットを廃止し、Node / Bun / ブラウザ共通の
 * `parallelWorker.ts` とインライン用ワーカースクリプトに置き換える。
 */
function rewriteParallelWorker(gluePath: string, outDir: string): void {
  const importPattern = /^import \{ startWorkers \} from ['"].*['"];\r?\n/m;
  const glue = readFileSync(gluePath, "utf8");
  if (!importPattern.test(glue)) {
    throw new Error(`expected startWorkers import in ${gluePath}`);
  }

  const workerScript = glue
    .replace(importPattern, "function startWorkers() {}\n")
    .replace(/^export \{ initSync, __wbg_init as default \};/m, "")
    .replace(/^export /gm, "");
  writeFileSync(
    join(outDir, "worker_script.ts"),
    `const workerScript: string = ${JSON.stringify(workerScript)};\nexport default workerScript;\n`,
  );

  writeFileSync(
    gluePath,
    glue.replace(
      importPattern,
      'import { startWorkers } from "../parallelWorker.js";\n',
    ),
  );
  rmSync(join(outDir, "snippets"), { recursive: true, force: true });
}

async function generateSpatialId(): Promise<void> {
  const crateDir = join(root, "wasm", "spatial-id");
  const packages = await metadata(crateDir);

  // プロファイルごとに出力先が分かれていて cargo のロックがぶつからないので、2つを同時にビルドする。
  await Promise.all([
    buildWasm({
      packages,
      crateDir,
      crate: "spatial_id_wasm",
      outDir: join(root, "src", "collection", "wasm", "gen"),
      outName: "spatial_id",
      profile: "release",
    }),
    buildWasm({
      packages,
      crateDir,
      crate: "spatial_id_wasm",
      outDir: join(root, "src", "collection", "wasm", "gen-parallel"),
      outName: "spatial_id",
      profile: "parallel",
      toolchain: "nightly",
      extraCargoArgs: [
        "--features",
        "parallel",
        "--config",
        ".cargo/parallel.toml",
      ],
      parallel: true,
    }),
  ]);

  console.log(
    `generated from spatial-id ${find(packages, "spatial-id").version}`,
  );
}

const selected = process.argv.slice(2);

const generators: Record<string, () => Promise<void>> = {
  "spatial-id": generateSpatialId,
};
for (const name of selected) {
  if (!Object.hasOwn(generators, name)) {
    throw new Error(
      `unknown target: ${name} (expected ${Object.keys(generators).join(", ")})`,
    );
  }
}
for (const [name, generate] of Object.entries(generators)) {
  if (selected.length === 0 || selected.includes(name)) await generate();
}
