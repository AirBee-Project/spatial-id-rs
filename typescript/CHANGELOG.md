# Changelog

## [0.1.0](https://github.com/AirBee-Project/spatial-id/compare/ts-v0.0.2...ts-v0.1.0) (2026-12-12)


### ⚠ BREAKING CHANGES

* **query:** CancellationTokenを削除
* **query:** shift_fxyを削除
* **ts:** filterMapValuesを削除
* **query:** 値だけの写像を整理
* **ts:** SpatialIdMap と Query の値は、安全な整数の number、string、boolean、undefined だけになる。小数の number と null は TypeError になる。
* geometryをWasm化し並列初期化をルートへ移動

### Added

* **collection:** SetとMap&lt;()&gt;の相互変換を追加 ([03653bd](https://github.com/AirBee-Project/spatial-id/commit/03653bd4e129bace77a02a811cf51ed4591916ec))
* **collection:** SetとMap&lt;()&gt;の相互変換を追加 ([f22a7f8](https://github.com/AirBee-Project/spatial-id/commit/f22a7f8ba984b3a9974f56acfc0d74b7cc3ce2aa))
* **disk:** DiskValueの型名を言語中立に変更 ([7f24188](https://github.com/AirBee-Project/spatial-id/commit/7f241888db686e5fc3c1fc8d74291546902249cc))
* **disk:** DiskValueの型名を言語中立に変更 ([b62509f](https://github.com/AirBee-Project/spatial-id/commit/b62509f5ad09d9c34f3c99d1ee649bed4e87edcb))
* geometryをWasm化し並列初期化をルートへ移動 ([1f898f4](https://github.com/AirBee-Project/spatial-id/commit/1f898f4c14b9f22cd078c878d97964a1793df77e))
* **query:** shift_fxyを削除 ([2276870](https://github.com/AirBee-Project/spatial-id/commit/2276870313590c2bac745bab4957f096ad1dec5f))
* **query:** 値だけの写像を整理 ([cc85419](https://github.com/AirBee-Project/spatial-id/commit/cc85419cb3be693010a8e55fc41d880c7457022a))
* **query:** 演算子をserdeで読み書き可能に ([6db2b78](https://github.com/AirBee-Project/spatial-id/commit/6db2b780ed974ffc8e0e9cf0929d465f642a83dc))
* **query:** 演算子をserdeで読み書き可能に ([4982695](https://github.com/AirBee-Project/spatial-id/commit/49826956f2f4555e64beab8446ae4c0af67e21d3))
* **ts:** filterMapValuesを削除 ([b065d33](https://github.com/AirBee-Project/spatial-id/commit/b065d3336f4814b6db1471cbe8bb781a78569b46))
* **ts:** HTTP版でemptyの値を読めるようにする ([37effc2](https://github.com/AirBee-Project/spatial-id/commit/37effc2ab2c0f1992110b8ccd99cdf1225ba964e))
* **ts:** コレクションにquery()を追加 ([f16d014](https://github.com/AirBee-Project/spatial-id/commit/f16d014a4747c94d1f02c61c60ec818f0d1a8780))
* **ts:** 値をDiskValueの型に限定 ([41dde62](https://github.com/AirBee-Project/spatial-id/commit/41dde62ea1869f0d30061876ef4c3ea059e389cf))


### Fixed

* CIのWasmパスとルート型定義を修正 ([93e3d58](https://github.com/AirBee-Project/spatial-id/commit/93e3d5867835bca87a688ebfbca18b22059bb39c))
* **ts:** package.jsonのメタデータを修正 ([35f4035](https://github.com/AirBee-Project/spatial-id/commit/35f4035d2736ea0b8a9ff5bc04bb4c00ee01adb3))
* **ts:** package.jsonのメタデータを修正 ([a457b01](https://github.com/AirBee-Project/spatial-id/commit/a457b01d4f298b9d77ddf3774811404a81c81c9d))
* **wasm:** 中断をAbortableで行う ([00b2461](https://github.com/AirBee-Project/spatial-id/commit/00b2461b29157f0a5bd7da695259551094ef1bcf))
* **wasm:** 中断をAbortableで行う ([968aed4](https://github.com/AirBee-Project/spatial-id/commit/968aed42a82a8a0e0b2e755f782ab333c2cd8661))
* リポジトリ名の変更に合わせてURLを更新 ([1f2c1d1](https://github.com/AirBee-Project/spatial-id/commit/1f2c1d1dbe936aa8dbe5596afe1f6a02cd788c64))
* リポジトリ名の変更に合わせてURLを更新 ([f2b764e](https://github.com/AirBee-Project/spatial-id/commit/f2b764ea60748181df77075db2cb930fbcaaa81f))


### Changed

* **query:** CancellationTokenを削除 ([a832638](https://github.com/AirBee-Project/spatial-id/commit/a83263854b8881073ffc889e2088e6b7e9315feb))
* **query:** NodeをQueryNodeに改名 ([38d9f01](https://github.com/AirBee-Project/spatial-id/commit/38d9f019af0d1721e02c9bbd64bd831da79efb5c))
* **query:** NodeをQueryNodeに改名 ([3f7f795](https://github.com/AirBee-Project/spatial-id/commit/3f7f79583a3c236779fe14fd86930790124194f3))
* **query:** Queryの差と積の演算を削除 ([61959a9](https://github.com/AirBee-Project/spatial-id/commit/61959a9cafdd0378c6d123b747aff2937a9371ee))
* **query:** Queryの差と積の演算を削除 ([2587418](https://github.com/AirBee-Project/spatial-id/commit/25874188bb3b64e04ff0ec5c2493124511556f89))
* **query:** SpatialIdSetのQuery入力を削除 ([078c46f](https://github.com/AirBee-Project/spatial-id/commit/078c46f75d9769b13f71660393e82f212ee3f91a))
* **query:** SpatialIdSetのQuery入力を削除 ([ddbe297](https://github.com/AirBee-Project/spatial-id/commit/ddbe297982aa7571f4f5e22dc3ce5a409840c386))
* **query:** zoom_outをzoom_out_fxyに改名 ([ae8cd41](https://github.com/AirBee-Project/spatial-id/commit/ae8cd41746dff6660617ebc1b026aa1b59ed99df))
* **query:** 空間演算の命名を統一しquery()を揃える ([dabfaea](https://github.com/AirBee-Project/spatial-id/commit/dabfaea3f9739cadfe32bda078001bfe086ca71a))
* **ts:** 空間IDのメソッド名をRustと統一 ([c08d13e](https://github.com/AirBee-Project/spatial-id/commit/c08d13ef66819c1dedb5df3b209d49fba684711b))
* **ts:** 空間IDのメソッド名をRustと統一 ([d35a12e](https://github.com/AirBee-Project/spatial-id/commit/d35a12e85bb8ec4183945e811c5af615d914a7fb))

## [0.0.2](https://github.com/AirBee-Project/spatial-id/compare/ts-v0.0.1...ts-v0.0.2) (2026-12-02)


### Added

* spatial-id-ts 0.10.4を取り込む ([b913087](https://github.com/AirBee-Project/spatial-id/commit/b913087edc1432e8149c8024b0d96f892c747007))
* TypeScript版を取り込む ([c36968b](https://github.com/AirBee-Project/spatial-id/commit/c36968b24d1a3ddc4e8e0d0eb6848199c96f601f))
* TypeScript版を取り込む ([42c8bbf](https://github.com/AirBee-Project/spatial-id/commit/42c8bbf1e8f338de2279abe033fd06b91c014313))
