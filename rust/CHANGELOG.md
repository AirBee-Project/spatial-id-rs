# Changelog

このプロジェクトの重要な変更はすべてこのファイルに記録する。

形式は [Keep a Changelog](https://keepachangelog.com/ja/1.1.0/) に基づき、
バージョン番号は [Semantic Versioning](https://semver.org/lang/ja/) に従う。

## [Unreleased]

## [0.2.0](https://github.com/AirBee-Project/spatial-id-rs/compare/v0.1.1...v0.2.0) - 2026-12-03

### Added

- JSON入出力をjson featureでstableにする
- PLATEAU の読み込みを no_std にする
- *(geometry)* 数値標高モデル(DEM)の XML を読み込めるようにする
- *(query)* [**breaking**] 結果をcollectで受け取る
- *(collection)* ディスク永続化コレクションを追加
- PLATEAU の CityGML 読み込みを追加

### Changed

- JSONをfeatureなしで常に使えるようにする
- *(geometry)* DEM の XML 読み込みを xmlparser に統一する
- PLATEAU を unstable に含める
- *(query)* [**breaking**] Filter系APIと実装を整理
- [**breaking**] 時間のみのメソッドを time_ 接頭辞に改名

### Fixed

- geojson を専用 feature に分離

## [0.1.1](https://github.com/AirBee-Project/spatial-id-rs/compare/v0.1.0...v0.1.1) - 2026-11-06

### Added

- SpatialId に型判定メソッドを追加

## [0.1.0] - 2026-11-04

### Added

- 初回リリース。
