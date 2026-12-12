# Changelog

このプロジェクトの重要な変更はすべてこのファイルに記録する。

形式は [Keep a Changelog](https://keepachangelog.com/ja/1.1.0/) に基づき、
バージョン番号は [Semantic Versioning](https://semver.org/lang/ja/) に従う。

## [Unreleased]

## [0.2.0](https://github.com/AirBee-Project/spatial-id/compare/v0.1.1...v0.2.0) - 2026-12-12

### Added

- *(query)* [**breaking**] shift_fxyを削除
- カノニカル列で、自身より後に出てこないFlexIdの集合を計算できるメソッドを追加
- *(query)* 演算子をserdeで読み書き可能に
- *(query)* [**breaking**] 値だけの写像を整理
- *(disk)* [**breaking**] binary型のDiskValueを削除
- *(disk)* [**breaking**] 128ビット整数のDiskValueを削除
- *(collection)* SetとMap<()>の相互変換を追加
- *(ts)* コレクションにquery()を追加
- *(disk)* DiskValueの型名を言語中立に変更
- JSON入出力をjson featureでstableにする
- PLATEAU の読み込みを no_std にする
- *(geometry)* 数値標高モデル(DEM)の XML を読み込めるようにする
- *(query)* [**breaking**] 結果をcollectで受け取る
- *(collection)* ディスク永続化コレクションを追加
- PLATEAU の CityGML 読み込みを追加

### Changed

- *(query)* filter_mapを削除
- *(query)* mapを削除
- *(query)* filterを削除
- *(query)* 出力の状態をenumに
- *(query)* 単項演算を1ノード1つに
- *(query)* 入れ子の検証をSourceに移す
- *(query)* [**breaking**] CancellationTokenを削除
- *(query)* NodeをQueryNodeに改名
- *(query)* 木をArcで持ち複製可能に
- *(collection)* DiskValueを閉じる
- *(query)* Queryの差と積の演算を削除
- *(query)* merge_with_defaultを削除
- *(query)* [**breaking**] MergePolicyを外部で実装不可にする
- *(query)* SpatialIdSetのQuery入力を削除
- *(query)* zoom_outをzoom_out_fxyに改名
- JSONをfeatureなしで常に使えるようにする
- *(geometry)* DEM の XML 読み込みを xmlparser に統一する
- PLATEAU を unstable に含める
- *(query)* [**breaking**] Filter系APIと実装を整理
- [**breaking**] 時間のみのメソッドを time_ 接頭辞に改名

### Fixed

- リポジトリ名の変更に合わせてURLを更新
- geojson を専用 feature に分離

### Other

- Revert "feat(query): 演算子をserdeで読み書き可能に"

## [0.1.1](https://github.com/AirBee-Project/spatial-id/compare/v0.1.0...v0.1.1) - 2026-11-06

### Added

- SpatialId に型判定メソッドを追加

## [0.1.0] - 2026-11-04

### Added

- 初回リリース。
