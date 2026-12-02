/**
 * 時空間 ID のコレクションが使う Wasm の設定。
 *
 * コレクションは保存先ごとにモジュールを分けている。
 *
 * - {@link SpatialIdIter}: コレクションの各メソッドが返すイテレーター
 * - {@link collection/mem!}: メモリに持つ集合とマップ
 * - {@link collection/http!}: disk 形式のファイルを HTTP の Range リクエストで読む、読み取り専用の集合とマップ
 *
 * コレクションと {@link query!Query} の中身は Wasm で持ち、最初に使ったときに同期で読み込む。
 * 処理を始める前に {@link enableParallel} を `await` すると、マルチコア用の Wasm に切り替えられる。
 * Cloudflare Workers では動かない。
 *
 * @module
 */

export { type RangeOf, type SingleOf, SpatialIdIter } from "./iter.js";
export { enableParallel } from "./raw.js";
