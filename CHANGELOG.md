# Changelog

このプロジェクトの重要な変更はすべてこのファイルに記録する。

形式は [Keep a Changelog](https://keepachangelog.com/ja/1.1.0/) に基づき、
バージョン番号は [Semantic Versioning](https://semver.org/lang/ja/) に従う。

## [Unreleased]

## [0.2.0](https://github.com/AirBee-Project/spatial-id-rs/compare/v0.1.1...v0.2.0) - 2026-12-01

### Added

- PLATEAU の読み込みを no_std にする
- *(collection)* 預けるページに上限を設定
- *(collection)* グループコミットを導入
- *(collection)* ページキャッシュを導入
- *(collection)* HTTPのRange読み出しを追加
- *(collection)* [**breaking**] 値の型を名前で記録
- *(query)* [**breaking**] 結果をcollectで受け取る
- *(query)* [**breaking**] 読み方をQueryの型で区別
- *(geometry)* 穴付きPolygonの三角形分割に対応
- *(query)* [**breaking**] Sourceに非同期の読み出しを追加
- *(collection)* diskにI/O統計のstatsを追加
- *(collection)* diskのSetとMapにSourceを実装
- *(collection)* diskのSetとMapにSourceを実装
- *(geometry)* Polygonの穴表現とwith_holesを追加
- *(geometry)* Polygonの統合関数を追加
- *(collection)* ディスク永続化コレクションを追加
- [**breaking**] 出力イテレーターをラッパー型へ統合
- *(id)* FlexIdのランダム生成と境界付きRangeIdを追加
- *(geometry)* Vec2型を追加しring_planeを統合
- *(geometry)* Polygon同士が同一平面上にあるか判定するis_coplanarとis_coplanar_epsilonを追加
- *(id)* ShortRelativeFlexIdからの変換を追加
- *(dimension)* DimensionSetからu8への変換を追加
- *(query)* try_filter_mapを追加し変換を簡素化
- [**breaking**] 公開enumにnon_exhaustiveを付与
- *(collection)* 同じ構造を共有するcompactを追加
- PLATEAU の属性を要素の木で保持
- [**breaking**] SpatialIdMap の value_set を削除
- PLATEAU の CityGML 読み込みを追加
- Query に into_map と into_set を追加

### Changed

- HTTP のページキャッシュに上限を付ける
- ページを階層ごとに先読みする
- PLATEAU を unstable に含める
- *(collection)* insertをバッファにためる
- *(collection)* 書く前に領域を確保
- *(collection)* IdIterとFlexEntryを改名
- *(collection)* disk形式をformatに分離
- *(collection)* [**breaking**] DiskErrorをStorageErrorに改名
- *(collection)* IoStatsへ改名しfile_sizeを分離
- *(query)* 逆算をinput_boundsに切り出し
- *(collection)* disk形式をcompioから分離
- *(collection)* mem::coreをモジュール内に隠蔽
- [**breaking**] MapIterとSetIterをIdIterへ統合
- [**breaking**] collection直下のmem再公開を削除
- common_descentとOverlapTargetsをid側へ移動
- jsonとtime_reconstructをcollection直下へ移動
- *(geometry)* is_coplanar_epsilonの法線計算をVec3Ecefの外積で書き換え
- *(geometry)* [**breaking**] with_epsilonをnew_epsilonに改名し_epsilon命名規則を統一
- *(query)* [**breaking**] Filter系APIと実装を整理
- *(geometry)* line_dda を Vec3FractionalId で実装
- *(collection)* compactのレビュー指摘を反映
- ソース読出しと木走査イテレーターを高速化
- *(collection)* 木の走査で子をプリフェッチする
- *(query)* 全体評価でソースの交差判定を省く
- *(query)* into_mapとZoomOutの親計算を高速化
- *(id)* FlexIdの4軸演算・包含交差判定・Z-order計算を高速化
- *(id)* difference の子の Vec 確保をなくす
- PLATEAU を建物と交通のフォルダに分割
- *(id)* 次元の集合を DimensionSet で表す
- *(collection)* Node の空を Option で表す
- *(collection)* インメモリコレクションを mem ディレクトリに集約
- [**breaking**] SpatialId から IntoIterator を外し flex_ids を追加
- [**breaking**] QueryOutput の要素を RangeId にする
- [**breaking**] SpatialIdSet と SpatialIdMap の出力を RangeId にする
- [**breaking**] time_with_span などの秒区間指定 API を削除
- [**breaking**] time_interval を廃止し i() を追加
- [**breaking**] 時間のみのメソッドを time_ 接頭辞に改名

### Fixed

- *(geometry)* 統合時の隙間と内包判定を修正
- geojson を専用 feature に分離
- no_std+rayonとwasm32並列に対応
- *(geometry)* [**breaking**] Polygon の生成時に頂点数・面積・自己交差を検証する
- quick-xml を 0.42 に更新

## [0.1.1](https://github.com/AirBee-Project/spatial-id-rs/compare/v0.1.0...v0.1.1) - 2026-11-06

### Added

- SpatialId に型判定メソッドを追加

## [0.1.0] - 2026-11-04

### Added

- 初回リリース。
