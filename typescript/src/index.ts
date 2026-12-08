/**
 * Wasm を使うモジュール（{@link geometry!}・{@link collection!}・{@link query!}）共通の設定。
 *
 * Wasm は最初に使ったときに単一スレッド版を同期で読み込む。
 * 処理を始める前に {@link enableParallel} を `await` すると、マルチコア用の Wasm に切り替えられる。
 * Cloudflare Workers では動かない。
 *
 * @module
 */

export { enableParallel } from "./wasm/runtime.js";
