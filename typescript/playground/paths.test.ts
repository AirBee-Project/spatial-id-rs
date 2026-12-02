import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const readText = (relative: string) =>
  readFileSync(new URL(relative, import.meta.url), "utf8");

const pkg = JSON.parse(readText("../package.json")) as {
  name: string;
  exports: Record<string, { "spatial-id-source": string }>;
};
const tsconfig = JSON.parse(
  readText("./tsconfig.json").replace(/^\s*\/\/.*$/gm, ""),
) as {
  compilerOptions: { paths: Record<string, string[]> };
};

describe("playground の paths", () => {
  it("package.json の exports と同じサブパスを同じソースへ対応づける", () => {
    const fromExports = Object.fromEntries(
      Object.entries(pkg.exports).map(([subpath, target]) => [
        `${pkg.name}${subpath.slice(1)}`,
        [target["spatial-id-source"].replace(/^\.\//, "../")],
      ]),
    );
    expect(tsconfig.compilerOptions.paths).toEqual(fromExports);
  });
});
