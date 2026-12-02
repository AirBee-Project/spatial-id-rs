// esbuild で束ねた browser-entry を Chrome で開き、単一スレッド版と並列版の結果を確かめる。
// 引数: 束ねたスクリプトを置いたディレクトリ
import { readFile } from "node:fs/promises";
import { createServer } from "node:http";
import { join } from "node:path";
import { chromium } from "playwright";

const dir = process.argv[2];
const html =
  '<!doctype html><meta charset="utf-8"><script type="module" src="/bundle.js"></script>';

// 並列版は SharedArrayBuffer を使うので、cross-origin isolation が要る。
const server = createServer(async (req, res) => {
  const headers = {
    "Cross-Origin-Opener-Policy": "same-origin",
    "Cross-Origin-Embedder-Policy": "require-corp",
  };
  if (req.url?.startsWith("/bundle.js")) {
    res.writeHead(200, { ...headers, "Content-Type": "text/javascript" });
    res.end(await readFile(join(dir, "bundle.js")));
  } else {
    res.writeHead(200, { ...headers, "Content-Type": "text/html" });
    res.end(html);
  }
}).listen(0);
await new Promise((resolve) => server.once("listening", resolve));
const origin = `http://localhost:${server.address().port}`;

// runner に入っている Google Chrome を使い、Playwright の Chromium をダウンロードしない。
const browser = await chromium.launch({ channel: "chrome" });
let failed = false;
try {
  for (const mode of ["single", "parallel"]) {
    // ページごとに Wasm の初期化状態が独立するよう、毎回新しいコンテキストを使う。
    const page = await (await browser.newContext()).newPage();
    page.on("console", (msg) => console.log(`[${mode}] ${msg.text()}`));
    page.on("pageerror", (err) => console.log(`[${mode}] pageerror: ${err}`));
    await page.goto(`${origin}/?mode=${mode}`);
    await page.waitForFunction(() => window.__result !== undefined, null, {
      timeout: 60_000,
    });
    const { ok, out } = await page.evaluate(() => window.__result);
    console.log(`${ok ? "ok" : "FAIL"} ${out}`);
    failed ||= !ok;
  }
} finally {
  await browser.close();
  server.close();
}
process.exit(failed ? 1 : 0);
