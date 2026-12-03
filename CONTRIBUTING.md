# 貢献

バグ報告・機能提案・ドキュメント修正・テスト追加など、あらゆる貢献を歓迎します。

# 共通

## 開発手順

1. 本リポジトリを fork する。
2. 作業用ブランチを `<種別>/<短い説明>(-<issue番号>)` の名前で作る（例: `feat/add-user-login-123`）。種別はコミットメッセージの type と同じ。
3. 開発し、下記の規約でコミットする。
4. 対象言語のチェックを手元で通す。
5. GitHub に push して Pull Request を作る。

## コミットメッセージ

[Conventional Commits](https://www.conventionalcommits.org/ja/v1.0.0/) に従う。リリース時のバージョンと [rust/CHANGELOG.md](rust/CHANGELOG.md) は `main` のコミットメッセージから自動生成されるため、PR のすべてのコミットが対象で、CI（commitlint）で検証される。

```
<type>(<scope>)!: <説明>
```

- type は英語、説明は日本語でよい。scope は任意。
- 互換性のない変更は type の直後に `!` をつける。

| type                                            | 用途                     | バージョンへの影響（`0.y.z`） |
| ----------------------------------------------- | ------------------------ | ----------------------------- |
| `feat`                                          | 新機能                   | `z`（`!` 付きなら `y`）       |
| `fix`                                           | バグ修正                 | `z`                           |
| `perf`                                          | 性能改善                 | `z`                           |
| `refactor`                                      | 動作を変えない整理       | `z`                           |
| `revert`                                        | 以前のコミットの取り消し | `z`                           |
| `docs`, `test`, `ci`, `build`, `chore`, `style` | コード以外・開発環境     | なし                          |

## Issue と Pull Request

### タイトルとラベル

- Issue と Pull Request のタイトルはコミットメッセージと同じ `<type>: <説明>` の形式にし、変更の種別（`feat:`、`fix:`、`docs:` など）をタイトルで区別する。
- Rust と TypeScript のどちらに関わるかは GitHub のラベルで区別する。
  - Rust に関わるものには `rust` ラベルを付ける。
  - TypeScript に関わるものには `typescript` ラベルを付ける。
  - 両方に関わるものには両方を付け、どちらにも当てはまらないものには付けない。

### Pull Request の作成

- 作業途中のコミットはレビュー前に整理する。
- 本文には変更の目的、関連する issue（`closes #123`）、動作確認の内容を書く。

## ドキュメント

設計思想は [docs/](docs/) に書く。

## サンプルデータ

テスト・ベンチマーク・サンプル実行で共通して使うデータは [assets/](assets/) に置く（`plateau/`、`dem/`、`riskmap/`）。GML や XML のような大きなデータファイルを追加するときは、PR の差分で折りたたまれるよう [.gitattributes](.gitattributes) に `linguist-generated=true` を設定する。

## ライセンスと権利

本プロジェクトは [The Clear BSD License](LICENSE) で提供しており、特許出願中の技術を含む（[PATENTS](PATENTS)）。Pull Request を送ることで、貢献者は次のことに同意したものとする。

- 貢献したコードやドキュメントが、本プロジェクトのライセンスで提供されること。
- 学生団体AirBee が、貢献を含む本ソフトウェアのライセンスを将来変更し、または別のライセンス（商用ライセンスを含む）を追加できること。
- 貢献したものについて、自身がこれらを許諾する権利を持っていること（所属先の規程などで権利が制限される場合は、事前に確認すること）。

# Rust

`rust/` ディレクトリで開発・チェックを行う。

## 独自コマンド

[rust/.cargo/config.toml](rust/.cargo/config.toml) のエイリアス。`rust/` ディレクトリで実行する。

| コマンド              | 内容                                                                                                     |
| --------------------- | -------------------------------------------------------------------------------------------------------- |
| `cargo play`          | 全 feature と tokio を有効にして [rust/playground/src/main.rs](rust/playground/src/main.rs) を実行する   |
| `cargo docsrs --open` | docs.rs と同じ設定（全 feature と `--cfg docsrs`）でドキュメントを作り、各 API に要る feature も表示する |

## ドキュメント

rustdoc は日本語・常体で書く（[docs/docs-rule.md](docs/docs-rule.md)）。設計思想は rustdoc ではなく [docs/](docs/) に書き、命名は [docs/method-naming.md](docs/method-naming.md) と [docs/file-naming-conventions.md](docs/file-naming-conventions.md) に従う。

## リリース手順

`spatial-id` の crates.io へのリリースは [release-plz](https://release-plz.dev/) で自動化している。

### バージョニングポリシー

[Semantic Versioning 2.0.0](https://semver.org/lang/ja/) と [Cargo の互換性規約](https://doc.rust-lang.org/cargo/reference/semver.html) に従う。

### リリースフロー

1. PR を `main` にマージする。コミットメッセージは Conventional Commits に従う。
2. `main` への push ごとに release-plz（`.github/workflows/release-plz.yml`）が `chore: release vX.Y.Z` という PR を作成・更新する。この PR にはバージョン更新、`rust/CHANGELOG.md` への節の追加、cargo-semver-checks の結果が含まれる。
3. release PR をレビューする。バージョンの上がり方が意図どおりか、CHANGELOG が利用者に伝わる表現かを確認する。
4. release PR をマージする。`release-plz-release` ジョブが crates.io へ publish（Trusted Publishing）し、タグ `vX.Y.Z` と GitHub Release を作る。
5. [crates.io](https://crates.io/crates/spatial-id)、[docs.rs](https://docs.rs/spatial-id) のビルド、GitHub Release を確認する。

### やってはいけないこと

release-plz は指定のファイルを自動編集するため、

- タグを手動でつけない。
- `rust/Cargo.toml` のバージョンを手動で上げない。
- `rust/CHANGELOG.md` の `## [Unreleased]` 見出しを消さない。

### yank

公開したバージョンに重大な問題があれば削除ではなく yank し、修正を含む新しいバージョンを通常の流れでリリースする。

```sh
cargo yank --version X.Y.Z spatial-id
```

# TypeScript

`typescript/` ディレクトリで開発を行う。

## 開発コマンド

```bash
cd typescript
bun install
bun run ci       # 型チェック、lint、ドキュメントの検証、テスト
bun run build
```

主なコマンドは次のとおり。

- `bun run check`: 型チェックと lint、フォーマットの確認
- `bun run fix`: lint とフォーマットの自動修正
- `bun run test`: テスト
- `bun run docs`: ドキュメントを監視モードで配信

## Wasm のビルド

`typescript/src/collection/wasm/gen`（単一スレッド版）と `typescript/src/collection/wasm/gen-parallel`（並列版）の Wasm は、`rust/` にある `spatial-id` crate から `bun run build` で生成する。必要なツールは次のとおり。

- cargo と `wasm32-unknown-unknown` ターゲット（`rustup target add wasm32-unknown-unknown`）
- 並列版用の nightly ツールチェインと `rust-src` コンポーネント（`rustup toolchain install nightly --component rust-src`）
- `typescript/wasm/spatial-id/Cargo.lock` と同じ版の `wasm-bindgen-cli`
- binaryen 133 の `wasm-opt`（任意。CI では必須）

## リリース手順

TypeScript パッケージ（`@airbee-project/spatial-id`）のリリースは [release-please](https://github.com/googleapis/release-please) で自動化している（`.github/workflows/ts-release.yml`）。

1. PR を `main` にマージする。`typescript/` 配下の変更がリリース対象になる。
2. `main` への push ごとに release-please がリリース PR を作成・更新する。この PR には `typescript/package.json` と `.release-please-manifest.json` のバージョン更新、`typescript/CHANGELOG.md` の更新が含まれる。
3. リリース PR をレビューしてマージする。自動でタグ `ts-vX.Y.Z` と GitHub Release が作成され、ビルドした tarball が添付される。

### やってはいけないこと

release-please は指定のファイルを自動編集するため、

- `ts-vX.Y.Z` タグを手動でつけない。
- `typescript/package.json` と `.release-please-manifest.json` のバージョンを手動で上げない。
