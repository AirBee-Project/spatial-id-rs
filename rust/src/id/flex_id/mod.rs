pub mod constructor;
pub mod convert;
#[cfg(feature = "unstable")]
pub mod encode;
pub mod impls;
pub mod ops;
#[cfg(any(test, feature = "random"))]
pub mod random;

use crate::{
    Error, Side,
    id::{
        dimension::{Dimension, DimensionSet},
        zoom_level::{TZoomLevel, ZoomLevel},
    },
};

/// FlexId の PartialOrd（位置はルート、続いてズーム 1, 2, … の各深さで F→X→Y→T の順）における 2 つの [`FlexId`] の関係。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ZOrderRel {
    /// 最初に食い違う位置で両方が割られており、左辺が下側（手前）、右辺が上側（奥）にある。互いに重ならない。
    Less,
    /// 2 つの [`FlexId`] が完全に一致している。
    Equal,
    /// 最初に食い違う位置で両方が割られており、左辺が上側（奥）、右辺が下側（手前）にある。互いに重ならない。
    Greater,
    /// 最初に食い違う位置で片方だけが割られている（包含関係にあるか、軸ごとに細かさが異なって包含し合わず FlexId の PartialOrd で比較できない）。
    Overlap {
        /// 最初に食い違う位置の直前まで一致している共通の祖先領域。両方の [`FlexId`] を含む。
        enclosing: FlexId,
        /// `enclosing` の直後の位置で、片方だけが割っている次元。
        split_dim: Dimension,
        /// `split_dim` でまだ割られていない（粗い）側が左辺（`self`）なら `true`、右辺（`other`）なら `false`。
        a_is_unsplit: bool,
    },
}

/// 拡張時空間IDを表現する型。
///
/// 各次元がズームレベルとインデックス値を持つ。
#[derive(Clone, Copy, PartialEq, Debug, Eq, Hash)]
pub struct FlexId {
    f_zoomlevel: ZoomLevel,
    f_index: i32,
    x_zoomlevel: ZoomLevel,
    x_index: u32,
    y_zoomlevel: ZoomLevel,
    y_index: u32,
    #[cfg(feature = "temporal_id")]
    t_zoomlevel: TZoomLevel,
    #[cfg(feature = "temporal_id")]
    t_index: u64,
}

impl FlexId {
    pub const UPPER_MAX: FlexId = FlexId {
        f_zoomlevel: ZoomLevel::MIN,
        f_index: 0,
        x_zoomlevel: ZoomLevel::MIN,
        x_index: 0,
        y_zoomlevel: ZoomLevel::MIN,
        y_index: 0,
        #[cfg(feature = "temporal_id")]
        t_zoomlevel: TZoomLevel::MIN,
        #[cfg(feature = "temporal_id")]
        t_index: 0,
    };

    pub const LOWER_MAX: FlexId = FlexId {
        f_zoomlevel: ZoomLevel::MIN,
        f_index: -1,
        x_zoomlevel: ZoomLevel::MIN,
        x_index: 0,
        y_zoomlevel: ZoomLevel::MIN,
        y_index: 0,
        #[cfg(feature = "temporal_id")]
        t_zoomlevel: TZoomLevel::MIN,
        #[cfg(feature = "temporal_id")]
        t_index: 0,
    };

    /// 全空間を重ならずに覆う最大の [`FlexId`]。`[UPPER_MAX, LOWER_MAX]` の順。
    pub(crate) const ROOTS: [FlexId; 2] = [Self::UPPER_MAX, Self::LOWER_MAX];

    /// [`ROOTS`](Self::ROOTS) のうち、自身を含むものの添字。
    pub(crate) fn root_index(&self) -> usize {
        usize::from(self.f_index.is_negative())
    }

    /// `target` を構成する FlexId を、含まれる [`ROOTS`](Self::ROOTS) ごとに振り分ける。
    ///
    /// どの FlexId も F の符号でどちらか一方のルートに丸ごと収まるので、振り分けた先で切り取らなくてよい。
    #[cfg(feature = "disk")]
    pub(crate) fn group_by_root(
        target: impl IntoIterator<Item = FlexId>,
    ) -> [alloc::vec::Vec<FlexId>; 2] {
        let mut groups = [alloc::vec::Vec::new(), alloc::vec::Vec::new()];
        for id in target {
            groups[id.root_index()].push(id);
        }
        groups
    }

    /// F/X/Y のズームレベルのうち、最も高いもの。
    pub(crate) fn spatial_max_zoomlevel(&self) -> ZoomLevel {
        self.f_zoomlevel.max(self.x_zoomlevel).max(self.y_zoomlevel)
    }

    pub fn f_zoomlevel(&self) -> u8 {
        self.f_zoomlevel.get()
    }
    pub fn x_zoomlevel(&self) -> u8 {
        self.x_zoomlevel.get()
    }
    pub fn y_zoomlevel(&self) -> u8 {
        self.y_zoomlevel.get()
    }
    /// 時間軸のズームレベル。1つの `TimeSegment` は `2^(35 - t_zoomlevel)` 秒。
    ///
    /// `temporal_id` feature 無効時は常に `0`（全時間）。
    pub fn t_zoomlevel(&self) -> u8 {
        #[cfg(feature = "temporal_id")]
        {
            self.t_zoomlevel.get()
        }

        #[cfg(not(feature = "temporal_id"))]
        {
            0
        }
    }

    /// フィールドを宣言順に並べたキー。
    ///
    /// FlexId の PartialOrd は全順序ではないので、同じ FlexId を隣に集めるためだけに並べるときに使う。順序に空間的な意味はない。
    pub(crate) fn field_key(&self) -> (u8, i32, u8, u32, u8, u32, u8, u64) {
        (
            self.f_zoomlevel(),
            self.f_index(),
            self.x_zoomlevel(),
            self.x_index(),
            self.y_zoomlevel(),
            self.y_index(),
            self.t_zoomlevel(),
            self.t_index(),
        )
    }

    pub fn f_index(&self) -> i32 {
        self.f_index
    }
    pub fn x_index(&self) -> u32 {
        self.x_index
    }
    pub fn y_index(&self) -> u32 {
        self.y_index
    }
    /// この [`FlexId`] の時間インデックス `{t}`。[`t_zoomlevel`](Self::t_zoomlevel) が決める `TimeSegment` 幅を単位とする。
    ///
    /// [`t_zoomlevel`](Self::t_zoomlevel) と対で読めば、木の `TimeSegment` `(zoom, index)` そのもの。
    /// `temporal_id` feature 無効時は常に `0`（全時間）。
    pub fn t_index(&self) -> u64 {
        #[cfg(feature = "temporal_id")]
        {
            self.t_index
        }

        #[cfg(not(feature = "temporal_id"))]
        {
            0
        }
    }

    /// 時間軸の `TimeSegment`（4軸目）を設定した新しい [`FlexId`] を返す（ビルダー形式）。
    ///
    /// 引数は空間3軸と同じ「**ズームレベル＋インデックス**」で、[`new`](Self::new) の
    /// `f_zoomlevel` / `f_index` と同じく [`Into<u8>`](Into) を受ける
    /// （[`TZoomLevel`] をそのまま渡すこともできる）。1つの `TimeSegment` は `2^(35 - t_zoomlevel)` 秒で、
    /// [`t_zoomlevel`](Self::t_zoomlevel) / [`t_index`](Self::t_index) で読むのと同じ形である。
    ///
    /// # [`SingleId`](crate::SingleId) / [`RangeId`](crate::RangeId) の [`time_with`](crate::SingleId::time_with) との違い
    ///
    /// あちらは仕様の `{i}/{t}`、つまり**秒数**＋インデックスを取る。[`FlexId`] は木の
    /// ノードアドレスであり `TimeSegment` を1個しか持てないため、**ズーム**で受ける。
    ///
    /// ```text
    /// # use spatial_id::SpatialId;
    /// single.time_with(1800, 809712)  // 1800 「秒」単位の 809712 番目
    /// flex  .time_with_segment(25, 7) // 「ズーム」25（=1024秒幅）の 7 番目
    /// ```
    ///
    /// 秒数のつもりで渡した値は、`1800` や `3600` なら `u8` に収まらずコンパイルエラー、
    /// `60` や `86400` ならズーム範囲外（最大35）で [`crate::SpatialIdError::ZOutOfRange`] になる。
    /// ただし `0..=35` の値は**どちらとも解釈できてしまう**ので注意すること。
    ///
    /// 任意秒数の間隔（`1800` など）を [`FlexId`] の集合として扱いたい場合は
    /// [`SingleId`](crate::SingleId) / [`RangeId`](crate::RangeId) に付けてから
    /// [`SingleId::flex_ids`](crate::SingleId::flex_ids) などで展開する（必要な数の `TimeSegment` へ自動的に分解される）。
    ///
    /// # バリデーション
    /// - `t_zoomlevel` が `35` を超える場合は [`crate::SpatialIdError::ZOutOfRange`] を返す。
    /// - `t_index` が `2^t_zoomlevel - 1` を超える場合は [`crate::SpatialIdError::TOutOfRange`] を返す。
    /// - `temporal_id` feature 無効時は全時間以外を [`crate::SpatialIdError::TIntervalError`] で拒否する。
    ///
    /// ```
    /// # use spatial_id::SpatialId;
    /// # #[cfg(feature = "temporal_id")]
    /// # {
    /// # use spatial_id::{FlexId, time::TZoomLevel};
    /// // ズーム25の TimeSegment は 2^(35-25) = 1024 秒幅。
    /// let id = FlexId::new(5, 3, 2, 3, 10, 1).unwrap().time_with_segment(25, 7).unwrap();
    /// assert_eq!((id.t_zoomlevel(), id.t_index()), (25, 7));
    /// assert_eq!(id.seconds_range(), (7 * 1024, 8 * 1024));
    ///
    /// // `TZoomLevel` をそのまま渡してもよい。
    /// let same = FlexId::new(5, 3, 2, 3, 10, 1)
    ///     .unwrap()
    ///     .time_with_segment(TZoomLevel::new(25).unwrap(), 7)
    ///     .unwrap();
    /// assert_eq!(same, id);
    ///
    /// // 秒数のつもりの値はズーム範囲外で弾かれる。
    /// assert!(FlexId::new(5, 3, 2, 3, 10, 1).unwrap().time_with_segment(60, 0).is_err());
    /// # }
    /// ```
    pub fn time_with_segment(
        self,
        t_zoomlevel: impl Into<u8>,
        t_index: u64,
    ) -> Result<Self, Error> {
        let tz = TZoomLevel::new(t_zoomlevel.into())?;
        tz.check_index(t_index)?;

        // 無効時の木はT軸を分割しないため、受け付けると挿入した時間区間がエラーも警告もなく
        // 全時間へ広がる（例: 1/4区間を入れると4倍になって戻る）。
        #[cfg(not(feature = "temporal_id"))]
        if tz.get() != 0 || t_index != 0 {
            return Err(crate::SpatialIdError::TIntervalError {
                i: tz.segment_seconds(),
            }
            .into());
        }

        Ok(unsafe { self.time_with_segment_unchecked(tz.get(), t_index) })
    }

    /// 時間の指定を外し、全時間へ戻した新しい [`FlexId`] を返す。
    ///
    /// ```
    /// # use spatial_id::SpatialId;
    /// # #[cfg(feature = "temporal_id")]
    /// # {
    /// # use spatial_id::{FlexId, SpatialId, time::TZoomLevel};
    /// let id = FlexId::new(5, 3, 2, 3, 10, 1)
    ///     .unwrap()
    ///     .time_with_segment(TZoomLevel::new(25).unwrap(), 7)
    ///     .unwrap();
    /// assert!(id.time_cleared().time_is_whole());
    /// # }
    /// ```
    pub fn time_cleared(self) -> Self {
        unsafe { self.time_with_segment_unchecked(0, 0) }
    }

    /// 検証を行わずに `TimeSegment`（4軸目）を設定した新しい [`FlexId`] を返す。
    ///
    /// # Safety
    ///
    /// - `zoom` は [`TZoomLevel::MAX`]（35）以下でなければならない。
    /// - `index` は `2^zoom - 1` 以下でなければならない。
    /// - `temporal_id` feature が無効な場合、`zoom == 0 && index == 0` でなければならない。
    pub(crate) unsafe fn time_with_segment_unchecked(
        #[cfg_attr(not(feature = "temporal_id"), allow(unused_mut))] mut self,
        zoom: u8,
        index: u64,
    ) -> Self {
        debug_assert!(TZoomLevel::new(zoom).is_ok_and(|z| z.check_index(index).is_ok()));

        #[cfg(feature = "temporal_id")]
        {
            self.t_zoomlevel = unsafe { TZoomLevel::new_unchecked(zoom) };
            self.t_index = index;
        }

        #[cfg(not(feature = "temporal_id"))]
        {
            debug_assert!(
                zoom == 0 && index == 0,
                "temporal_id 無効時に TimeSegment ({zoom}, {index}) を設定しようとした"
            );
            let _ = (zoom, index);
        }

        self
    }

    /// 指定したズームレベルでの空間的な親ID（包含する最小のFlexId）を返す。
    /// 指定されたズームが現在のズーム以上の場合は、各軸についてそのままのズームとインデックスを返す。
    pub fn spatial_parent_at_zoom(&self, target_z: u8) -> Result<FlexId, Error> {
        Ok(self.ancestor_at([
            self.f_zoomlevel().min(target_z),
            self.x_zoomlevel().min(target_z),
            self.y_zoomlevel().min(target_z),
            self.t_zoomlevel(),
        ]))
    }

    /// F方向で二つに切り分ける。[`ZoomLevel::MAX`] なら [`None`]。
    ///
    /// 分割後も各軸が有効範囲に収まることは構築時に保証される（F は
    /// `[-2^z, 2^z-1]` を2倍して `side` を足すと過不足なく `z+1` の範囲になり、
    /// X/Y は値を変えずに引き継ぐ）ため、[`FlexId::new`] の再検証を通さない。
    #[inline]
    pub(crate) fn split_f(&self, side: Side) -> Option<FlexId> {
        let f_zoomlevel = self.f_zoomlevel.deeper()?;
        let f_index = self.f_index * 2 + side as i32;
        debug_assert!(f_zoomlevel.check_f(f_index).is_ok(), "分割後のFが範囲外");

        Some(FlexId {
            f_zoomlevel,
            f_index,
            x_zoomlevel: self.x_zoomlevel,
            x_index: self.x_index,
            y_zoomlevel: self.y_zoomlevel,
            y_index: self.y_index,
            #[cfg(feature = "temporal_id")]
            t_zoomlevel: self.t_zoomlevel,
            #[cfg(feature = "temporal_id")]
            t_index: self.t_index,
        })
    }

    /// X方向で二つに切り分ける。[`ZoomLevel::MAX`] なら [`None`]。
    ///
    /// 再検証を省ける理由は [`split_f`](Self::split_f) と同じ。
    #[inline]
    pub(crate) fn split_x(&self, side: Side) -> Option<FlexId> {
        let x_zoomlevel = self.x_zoomlevel.deeper()?;
        let x_index = self.x_index * 2 + side as u32;
        debug_assert!(x_zoomlevel.check_x(x_index).is_ok(), "分割後のXが範囲外");

        Some(FlexId {
            f_zoomlevel: self.f_zoomlevel,
            f_index: self.f_index,
            x_zoomlevel,
            x_index,
            y_zoomlevel: self.y_zoomlevel,
            y_index: self.y_index,
            #[cfg(feature = "temporal_id")]
            t_zoomlevel: self.t_zoomlevel,
            #[cfg(feature = "temporal_id")]
            t_index: self.t_index,
        })
    }

    /// Y方向で二つに切り分ける。[`ZoomLevel::MAX`] なら [`None`]。
    ///
    /// 再検証を省ける理由は [`split_f`](Self::split_f) と同じ。
    #[inline]
    pub(crate) fn split_y(&self, side: Side) -> Option<FlexId> {
        let y_zoomlevel = self.y_zoomlevel.deeper()?;
        let y_index = self.y_index * 2 + side as u32;
        debug_assert!(y_zoomlevel.check_y(y_index).is_ok(), "分割後のYが範囲外");

        Some(FlexId {
            f_zoomlevel: self.f_zoomlevel,
            f_index: self.f_index,
            x_zoomlevel: self.x_zoomlevel,
            x_index: self.x_index,
            y_zoomlevel,
            y_index,
            #[cfg(feature = "temporal_id")]
            t_zoomlevel: self.t_zoomlevel,
            #[cfg(feature = "temporal_id")]
            t_index: self.t_index,
        })
    }

    /// 時間軸で二つに切り分ける。[`TZoomLevel::MAX`] なら [`None`]。
    ///
    /// 再検証を省ける理由は [`split_f`](Self::split_f) と同じ
    /// （インデックスを2倍して `side` を足すと過不足なく1段深い範囲になる）。
    #[cfg(feature = "temporal_id")]
    #[inline]
    pub(crate) fn split_t(&self, side: Side) -> Option<FlexId> {
        let t_zoomlevel = self.t_zoomlevel.deeper()?;
        let t_index = self.t_index * 2 + side as u64;
        debug_assert!(
            t_zoomlevel.check_index(t_index).is_ok(),
            "分割後のTが範囲外"
        );

        Some(FlexId {
            f_zoomlevel: self.f_zoomlevel,
            f_index: self.f_index,
            x_zoomlevel: self.x_zoomlevel,
            x_index: self.x_index,
            y_zoomlevel: self.y_zoomlevel,
            y_index: self.y_index,
            t_zoomlevel,
            t_index,
        })
    }

    /// 時間軸で二つに切り分ける。
    ///
    /// `temporal_id` feature 無効時は時間軸が存在せず、全時間は分割できないので常に
    /// [`None`]。木も3軸なのでこの経路には来ない。
    #[cfg(not(feature = "temporal_id"))]
    #[inline]
    pub(crate) fn split_t(&self, _side: Side) -> Option<FlexId> {
        None
    }

    /// `dimension` 方向のズームレベルを返す。軸を値で選ぶ必要があるFlexTreeの実装用。
    #[inline]
    pub(crate) fn zoomlevel_on(&self, dimension: Dimension) -> u8 {
        match dimension {
            Dimension::F => self.f_zoomlevel(),
            Dimension::X => self.x_zoomlevel(),
            Dimension::Y => self.y_zoomlevel(),
            Dimension::T => self.t_zoomlevel(),
        }
    }

    /// `dimension` 方向のインデックスを返す。次元ごとに幅が違うので `i64` に揃える。
    #[inline]
    pub(crate) fn index_on(&self, dimension: Dimension) -> i64 {
        match dimension {
            Dimension::F => i64::from(self.f_index()),
            Dimension::X => i64::from(self.x_index()),
            Dimension::Y => i64::from(self.y_index()),
            Dimension::T => self.t_index() as i64,
        }
    }

    /// 次元ごとのズームレベル `zoom`（[`Dimension::ALL`] の順）での自身の祖先を返す。
    /// `zoom` の各値は自身のその次元のズーム以下であること。
    #[inline]
    pub(crate) fn ancestor_at(&self, zoom: [u8; 4]) -> FlexId {
        let [f, x, y, t] = zoom;
        debug_assert!(
            Dimension::ALL
                .iter()
                .all(|&d| zoom[d as usize] <= self.zoomlevel_on(d))
        );
        #[cfg(not(feature = "temporal_id"))]
        let _ = t;
        // SAFETY: 祖先のズームは自身のズーム以下なので、どれも有効なズームレベル
        unsafe {
            FlexId {
                f_zoomlevel: ZoomLevel::new_unchecked(f),
                f_index: self.f_index >> (self.f_zoomlevel() - f),
                x_zoomlevel: ZoomLevel::new_unchecked(x),
                x_index: self.x_index >> (self.x_zoomlevel() - x),
                y_zoomlevel: ZoomLevel::new_unchecked(y),
                y_index: self.y_index >> (self.y_zoomlevel() - y),
                #[cfg(feature = "temporal_id")]
                t_zoomlevel: TZoomLevel::new_unchecked(t),
                #[cfg(feature = "temporal_id")]
                t_index: self.t_index >> (self.t_zoomlevel() - t),
            }
        }
    }

    /// `dimension` 方向で二つに切り分けた `side` 側を返す。その軸が最大ズームなら [`None`]。軸を値で選ぶ必要があるFlexTreeの実装用。
    #[inline]
    pub(crate) fn split_on(&self, dimension: Dimension, side: Side) -> Option<FlexId> {
        match dimension {
            Dimension::F => self.split_f(side),
            Dimension::X => self.split_x(side),
            Dimension::Y => self.split_y(side),
            Dimension::T => self.split_t(side),
        }
    }

    /// `dimension` 方向で二つに切り分けた `[Lower 側, Upper 側]`。その軸が最大ズームなら [`None`]。
    #[cfg(any(feature = "disk", feature = "http"))]
    #[inline]
    pub(crate) fn halves(&self, dimension: Dimension) -> Option<[FlexId; 2]> {
        Some([
            self.split_on(dimension, Side::Lower)?,
            self.split_on(dimension, Side::Upper)?,
        ])
    }

    /// `dimension` 方向で二つに切り分けた側のうち、`target` を含む側を返す。その次元が最大ズームなら [`None`]。
    #[cfg(test)]
    pub(crate) fn split_toward(&self, dimension: Dimension, target: &FlexId) -> Option<FlexId> {
        let upper = self.split_on(dimension, Side::Upper)?;
        if upper.contains(target) {
            Some(upper)
        } else {
            self.split_on(dimension, Side::Lower)
        }
    }

    /// `dimension` 方向で二つに切り分けた側のうち、`target` を含む側。
    /// `target` は自身に含まれ、その次元で自身より細かいこと。
    #[inline]
    pub(crate) fn side_toward(&self, dimension: Dimension, target: &FlexId) -> Side {
        let shift = target.zoomlevel_on(dimension) - self.zoomlevel_on(dimension) - 1;
        if (target.index_on(dimension) >> shift) & 1 == 1 {
            Side::Upper
        } else {
            Side::Lower
        }
    }

    /// 自身が `other` より細かい次元の集合。
    #[inline]
    pub(crate) fn finer_dimensions_than(&self, other: &FlexId) -> DimensionSet {
        DimensionSet::from_bits(
            u8::from(self.f_zoomlevel > other.f_zoomlevel)
                | (u8::from(self.x_zoomlevel > other.x_zoomlevel) << 1)
                | (u8::from(self.y_zoomlevel > other.y_zoomlevel) << 2)
                | (u8::from(self.t_zoomlevel() > other.t_zoomlevel()) << 3),
        )
    }

    /// FlexId の PartialOrd に沿って並べ替えるためのキーを返す。
    ///
    /// 先に割る位置を上位ビットとし、各位置の側（上側なら 1、割られていなければ 0）を並べた値。
    /// FlexId の Z-order 列（[`QueryIter`](crate::query::QueryIter) が満たす列）は、
    /// このキーの狭義の昇順に並ぶ。
    #[cfg(any(feature = "unstable", test))]
    pub fn zorder_key(&self) -> u128 {
        /// 下位 30 ビットを `b_29` が bit 116、`b_0` が bit 0 に来るよう 4 ビットおきに広げる。
        #[inline(always)]
        const fn spread_4_u32(v: u32) -> u128 {
            let mut x = v as u128;
            x = (x | (x << 48)) & 0x0000_FFFF_0000_0000_0000_FFFF;
            x = (x | (x << 24)) & 0x0000_00FF_0000_00FF_0000_00FF_0000_00FF;
            x = (x | (x << 12)) & 0x000F_000F_000F_000F_000F_000F_000F_000F;
            x = (x | (x << 6)) & 0x0303_0303_0303_0303_0303_0303_0303_0303;
            (x | (x << 3)) & 0x1111_1111_1111_1111_1111_1111_1111_1111
        }

        let f_aligned = ((self.f_index() as u32) << (30 - self.f_zoomlevel())) & 0x3FFF_FFFF;
        let x_aligned = self.x_index() << (30 - self.x_zoomlevel());
        let y_aligned = self.y_index() << (30 - self.y_zoomlevel());
        let t_aligned = self.t_index() << (35 - self.t_zoomlevel());
        let t_top30 = (t_aligned >> 5) as u32;
        let t_bot5 = (t_aligned & 0x1F) as u128;

        let interleaved_30 = (spread_4_u32(f_aligned) << 3)
            | (spread_4_u32(x_aligned) << 2)
            | (spread_4_u32(y_aligned) << 1)
            | spread_4_u32(t_top30);

        ((self.root_index() as u128) << 125) | (interleaved_30 << 5) | t_bot5
    }

    /// カノニカル列で自身が出てきた時点で、もう出てこない領域を返す。
    ///
    /// 根から自身への経路が上側（配置コード 1）へ進む位置のそれぞれで、下側に外れた子
    /// `q_k` を返す（FlexTree-Theory 付録の定理）。同じ FlexTree のカノニカル列について、
    /// 自身以外のデータ `t` は次の 3 つが同値になる。
    ///
    /// 1. `t` は自身より前に出てくる。
    /// 2. `t` は、返した領域のどれかと重なる。
    /// 3. `t` は、返した領域のどれかに含まれる。
    ///
    /// よって返した領域と重なるデータは自身のあとには出てこない。返す領域は互いに重ならず、
    /// カノニカル列の順（浅い位置から深い位置の順）に並ぶ。
    ///
    /// 全空間は [`UPPER_MAX`](Self::UPPER_MAX)・[`LOWER_MAX`](Self::LOWER_MAX) の 2 つのルートにこの順で分かれるので、
    /// 自身が [`LOWER_MAX`](Self::LOWER_MAX) 側にあれば、先頭に [`UPPER_MAX`](Self::UPPER_MAX) 全体を返す。
    ///
    /// 個数は経路上の配置コード 1 の数で、各次元のインデックスの 1 のビット数の和
    /// （と、[`LOWER_MAX`](Self::LOWER_MAX) 側なら 1）に等しい。
    ///
    /// ```
    /// # use spatial_id::SpatialId;
    /// # use spatial_id::FlexId;
    /// // F, X, Y の順に 1 段ずつ割り、配置コードは 1, 0, 1。
    /// let s = FlexId::new(1, 1, 1, 0, 1, 1).unwrap();
    /// let passed: Vec<FlexId> = s.passed_regions().collect();
    /// assert_eq!(
    ///     passed,
    ///     [
    ///         FlexId::new(1, 0, 0, 0, 0, 0).unwrap(), // F で下側に外れた子
    ///         FlexId::new(1, 1, 1, 0, 1, 0).unwrap(), // Y で下側に外れた子
    ///     ]
    /// );
    /// ```
    pub fn passed_regions(&self) -> impl ExactSizeIterator<Item = FlexId> {
        let id = *self;
        let in_lower_root = id.root_index() == 1;
        // F はルート（符号）より下の `f_zoomlevel` ビットだけが配置コード
        let f_bits = (id.f_index() as u32) & ((1u32 << id.f_zoomlevel()) - 1);
        let ones = f_bits.count_ones()
            + id.x_index().count_ones()
            + id.y_index().count_ones()
            + id.t_index().count_ones();

        // 経路上で次に調べる位置。ズーム深さ `depth` で `Dimension::ALL[dim]` を割る位置で、
        // FlexId の PartialOrd の順（深さ順、同じ深さなら F→X→Y→T）に進む。
        let (mut depth, mut dim) = (0u8, 0usize);
        (0..ones as usize + usize::from(in_lower_root)).map(move |i| {
            if in_lower_root && i == 0 {
                return FlexId::UPPER_MAX;
            }
            // 残りの個数ぶんしか呼ばれないので、この先に配置コード 1 の位置が必ずある
            loop {
                let (d, dimension) = (depth, Dimension::ALL[dim]);
                dim += 1;
                if dim == Dimension::ALL.len() {
                    dim = 0;
                    depth += 1;
                }

                let z = id.zoomlevel_on(dimension);
                if d >= z || (id.index_on(dimension) >> (z - 1 - d)) & 1 == 0 {
                    continue;
                }

                // この位置で割った側（上側）の子。各次元はこの位置までに割り終えたぶんだけ深い。
                let zoom =
                    Dimension::ALL.map(|e| id.zoomlevel_on(e).min(d + u8::from(e <= dimension)));
                let mut q = id.ancestor_at(zoom);
                // 最後に割った次元の配置コードを 1 から 0 へ反転し、下側に外れた子にする
                match dimension {
                    Dimension::F => q.f_index &= !1,
                    Dimension::X => q.x_index &= !1,
                    Dimension::Y => q.y_index &= !1,
                    #[cfg(feature = "temporal_id")]
                    Dimension::T => q.t_index &= !1,
                    #[cfg(not(feature = "temporal_id"))]
                    Dimension::T => unreachable!("temporal_id 無効時は T を割らない"),
                }
                return q;
            }
        })
    }

    /// FlexId の PartialOrd における `self` と `other` の関係を求める。
    ///
    /// 両方が割られた位置で先に食い違えば [`ZOrderRel::Less`] または [`ZOrderRel::Greater`]、
    /// 完全一致なら [`ZOrderRel::Equal`]、片方だけが割られた位置で先に食い違えば
    /// 揃えるために割るべき共通祖先領域と次元を持つ [`ZOrderRel::Overlap`] を返す。
    #[inline]
    pub(crate) fn zorder_rel(&self, other: &FlexId) -> ZOrderRel {
        match self.root_index().cmp(&other.root_index()) {
            core::cmp::Ordering::Less => return ZOrderRel::Less,
            core::cmp::Ordering::Greater => return ZOrderRel::Greater,
            core::cmp::Ordering::Equal => {}
        }

        let Some((agree, split_dim)) = self.first_zorder_diff(other) else {
            return ZOrderRel::Equal;
        };

        let (za, zb) = (self.zoomlevel_on(split_dim), other.zoomlevel_on(split_dim));
        if agree < za.min(zb) {
            if (self.index_on(split_dim) >> (za - 1 - agree)) & 1 == 0 {
                ZOrderRel::Less
            } else {
                ZOrderRel::Greater
            }
        } else {
            ZOrderRel::Overlap {
                enclosing: self.common_zorder_ancestor(other, agree, split_dim),
                split_dim,
                a_is_unsplit: za < zb,
            }
        }
    }

    /// 同じルート内で `self` が FlexId の PartialOrd で `other` より前にあるなら、
    /// 分岐する共通の祖先領域・割る次元・その次元でのズーム深さを返す。
    #[inline]
    pub(crate) fn zorder_fork(&self, other: &FlexId) -> Option<(FlexId, Dimension, u8)> {
        if self.root_index() != other.root_index() {
            return None;
        }
        let (agree, split_dim) = self.first_zorder_diff(other)?;
        let (za, zb) = (self.zoomlevel_on(split_dim), other.zoomlevel_on(split_dim));
        if agree >= za.min(zb) || (self.index_on(split_dim) >> (za - 1 - agree)) & 1 != 0 {
            return None;
        }
        Some((
            self.common_zorder_ancestor(other, agree, split_dim),
            split_dim,
            agree,
        ))
    }

    /// 同じルート内で、FlexId の PartialOrd において `self` と `other` が最初に食い違う `(一致ズーム深さ, 次元)` を返す。
    /// `self == other` なら [`None`]。
    #[inline]
    fn first_zorder_diff(&self, other: &FlexId) -> Option<(u8, Dimension)> {
        let mut best_agree = u8::MAX;
        let mut best_dim = Dimension::F;

        {
            let (za, zb) = (self.f_zoomlevel(), other.f_zoomlevel());
            let deepest = za.min(zb);
            let diff =
                ((self.f_index() >> (za - deepest)) ^ (other.f_index() >> (zb - deepest))) as u32;
            if diff != 0 || za != zb {
                let agree = deepest - (u32::BITS - diff.leading_zeros()) as u8;
                best_agree = agree;
            }
        }

        #[inline(always)]
        fn check_u32(
            za: u8,
            ia: u32,
            zb: u8,
            ib: u32,
            d: Dimension,
            best_agree: &mut u8,
            best_dim: &mut Dimension,
        ) {
            let deepest = za.min(zb);
            let diff = (ia >> (za - deepest)) ^ (ib >> (zb - deepest));
            if diff != 0 || za != zb {
                let agree = deepest - (u32::BITS - diff.leading_zeros()) as u8;
                if agree < *best_agree {
                    *best_agree = agree;
                    *best_dim = d;
                }
            }
        }

        check_u32(
            self.x_zoomlevel(),
            self.x_index(),
            other.x_zoomlevel(),
            other.x_index(),
            Dimension::X,
            &mut best_agree,
            &mut best_dim,
        );
        check_u32(
            self.y_zoomlevel(),
            self.y_index(),
            other.y_zoomlevel(),
            other.y_index(),
            Dimension::Y,
            &mut best_agree,
            &mut best_dim,
        );

        #[cfg(feature = "temporal_id")]
        {
            let (za, zb) = (self.t_zoomlevel(), other.t_zoomlevel());
            let deepest = za.min(zb);
            let diff = (self.t_index() >> (za - deepest)) ^ (other.t_index() >> (zb - deepest));
            if diff != 0 || za != zb {
                let agree = deepest - (u64::BITS - diff.leading_zeros()) as u8;
                if agree < best_agree {
                    best_agree = agree;
                    best_dim = Dimension::T;
                }
            }
        }

        (best_agree != u8::MAX).then_some((best_agree, best_dim))
    }

    /// 最初に食い違う `(agree, split_dim)` の直前まで一致している共通の祖先領域を返す。
    #[inline]
    fn common_zorder_ancestor(&self, other: &FlexId, agree: u8, split_dim: Dimension) -> FlexId {
        let zoom = Dimension::ALL.map(|d| {
            self.zoomlevel_on(d)
                .min(other.zoomlevel_on(d))
                .min(agree + u8::from(d < split_dim))
        });
        self.ancestor_at(zoom)
    }

    /// 行き先 `region`・その先の Node がそれぞれ `a`・`b` の 2 つの Skip が、領域 `self` から
    /// 途中で割らずに一緒に降りられる一番狭い領域。
    ///
    /// 1段ずつ降りると、各次元をズームの浅い順（同じなら F→X→Y→T）に1段ずつ深くしていく。
    /// 次元ごとに「両方の行き先が同じ側にいられる一番深いズーム」で止まり、そこで降りられなくなる
    /// 次元のうち一番先に順番が来るもので全体が止まる。止まる位置は次元ごとに直接求まるので、
    /// Skip の長さぶん1段ずつ辿らない。
    ///
    /// `split_a`・`split_b` はそれぞれの先の Node が割っている次元の集合。
    #[inline]
    pub(crate) fn common_descent(
        &self,
        (region_a, split_a): (&FlexId, DimensionSet),
        (region_b, split_b): (&FlexId, DimensionSet),
    ) -> FlexId {
        let splits = split_a | split_b;

        #[inline(always)]
        fn agree_u32(za: u8, ia: u32, zb: u8, ib: u32) -> u8 {
            let deepest = za.min(zb);
            let diff = (ia >> (za - deepest)) ^ (ib >> (zb - deepest));
            deepest - (u32::BITS - diff.leading_zeros()) as u8
        }

        let (fa, fb) = (region_a.f_zoomlevel(), region_b.f_zoomlevel());
        let f_agree = {
            let deepest = fa.min(fb);
            let diff = ((region_a.f_index() >> (fa - deepest))
                ^ (region_b.f_index() >> (fb - deepest))) as u32;
            deepest - (u32::BITS - diff.leading_zeros()) as u8
        };
        let (xa, xb) = (region_a.x_zoomlevel(), region_b.x_zoomlevel());
        let x_agree = agree_u32(xa, region_a.x_index(), xb, region_b.x_index());
        let (ya, yb) = (region_a.y_zoomlevel(), region_b.y_zoomlevel());
        let y_agree = agree_u32(ya, region_a.y_index(), yb, region_b.y_index());
        let (ta, tb) = (region_a.t_zoomlevel(), region_b.t_zoomlevel());
        let t_agree = {
            let deepest = ta.min(tb);
            let diff =
                (region_a.t_index() >> (ta - deepest)) ^ (region_b.t_index() >> (tb - deepest));
            deepest - (u64::BITS - diff.leading_zeros()) as u8
        };

        let bound = [f_agree, x_agree, y_agree, t_agree];
        let blocks = [
            fa > f_agree || fb > f_agree || splits.contains(Dimension::F),
            xa > x_agree || xb > x_agree || splits.contains(Dimension::X),
            ya > y_agree || yb > y_agree || splits.contains(Dimension::Y),
            ta > t_agree || tb > t_agree || splits.contains(Dimension::T),
        ];

        let mut stop_bound = u8::MAX;
        let mut stop_dim = Dimension::F;
        for d in Dimension::ALL {
            let i = d as usize;
            if blocks[i] && bound[i] < stop_bound {
                stop_bound = bound[i];
                stop_dim = d;
            }
        }

        let zoom = Dimension::ALL.map(|d| {
            let reach = if stop_bound == u8::MAX {
                bound[d as usize]
            } else {
                // 止まる次元より前の次元は、同じ深さの番を1段ぶん先に済ませている
                bound[d as usize].min(stop_bound + u8::from(d < stop_dim))
            };
            self.zoomlevel_on(d).max(reach)
        });
        region_a.ancestor_at(zoom)
    }

    /// `dimensions` のうち、自身のズームが一番粗い次元を返す。同じズームなら F→X→Y→T の順。空なら [`None`]。
    #[inline]
    pub(crate) fn coarsest_dimension_in(&self, dimensions: DimensionSet) -> Option<Dimension> {
        if dimensions.is_empty() {
            return None;
        }
        let mut best_z = u8::MAX;
        let mut best_dim = Dimension::F;
        if dimensions.contains(Dimension::F) {
            best_z = self.f_zoomlevel();
        }
        if dimensions.contains(Dimension::X) {
            let z = self.x_zoomlevel();
            if z < best_z {
                best_z = z;
                best_dim = Dimension::X;
            }
        }
        if dimensions.contains(Dimension::Y) {
            let z = self.y_zoomlevel();
            if z < best_z {
                #[cfg(feature = "temporal_id")]
                {
                    best_z = z;
                }
                best_dim = Dimension::Y;
            }
        }
        #[cfg(feature = "temporal_id")]
        if dimensions.contains(Dimension::T) {
            let z = self.t_zoomlevel();
            if z < best_z {
                best_dim = Dimension::T;
            }
        }
        Some(best_dim)
    }

    /// この [`FlexId`] が `other` と **面を共有** しているかを判定する。X 軸は循環（対蹠経度で東西端が接続）を考慮する。辺・頂点だけで接する場合、領域が重なる場合、離れている場合はいずれも `false` を返す。判定は空間 3 軸（F / X / Y）のみで行い、時間 ID は考慮しない。
    ///
    /// ```
    /// # use spatial_id::SpatialId;
    /// # use spatial_id::FlexId;
    /// let a = FlexId::new(4, 5, 4, 5, 4, 5).unwrap();
    /// let east = FlexId::new(4, 5, 4, 6, 4, 5).unwrap(); // X+1（面で接する）
    /// let diag = FlexId::new(4, 5, 4, 6, 4, 6).unwrap(); // X+1,Y+1（辺で接する）
    /// assert!(a.spatial_is_face_neighbor(&east));
    /// assert!(!a.spatial_is_face_neighbor(&diag));
    /// assert!(!a.spatial_is_face_neighbor(&a)); // 重なり（自身）は面共有ではない
    /// ```
    pub fn spatial_is_face_neighbor(&self, other: &FlexId) -> bool {
        #[derive(PartialEq)]
        enum Rel {
            Overlap,
            Adjacent,
            Separated,
        }

        fn dimension_range(zoom: u8, index: i64, common: u8) -> (i64, i64) {
            let shift = (common - zoom) as i64;
            (index << shift, ((index + 1) << shift) - 1)
        }

        fn classify(a: (i64, i64), b: (i64, i64), cyclic_width: Option<i64>) -> Rel {
            if a.0.max(b.0) <= a.1.min(b.1) {
                return Rel::Overlap;
            }
            let mut adjacent = a.1 + 1 == b.0 || b.1 + 1 == a.0;
            if let Some(w) = cyclic_width
                && ((a.1 + 1).rem_euclid(w) == b.0.rem_euclid(w)
                    || (b.1 + 1).rem_euclid(w) == a.0.rem_euclid(w))
            {
                adjacent = true;
            }
            if adjacent {
                Rel::Adjacent
            } else {
                Rel::Separated
            }
        }

        let cf = self.f_zoomlevel().max(other.f_zoomlevel());
        let rf = classify(
            dimension_range(self.f_zoomlevel(), self.f_index() as i64, cf),
            dimension_range(other.f_zoomlevel(), other.f_index() as i64, cf),
            None,
        );
        let cx = self.x_zoomlevel().max(other.x_zoomlevel());
        let rx = classify(
            dimension_range(self.x_zoomlevel(), self.x_index() as i64, cx),
            dimension_range(other.x_zoomlevel(), other.x_index() as i64, cx),
            Some(1i64 << cx),
        );
        let cy = self.y_zoomlevel().max(other.y_zoomlevel());
        let ry = classify(
            dimension_range(self.y_zoomlevel(), self.y_index() as i64, cy),
            dimension_range(other.y_zoomlevel(), other.y_index() as i64, cy),
            None,
        );

        let rels = [rf, rx, ry];
        rels.iter().filter(|r| **r == Rel::Adjacent).count() == 1
            && rels.iter().filter(|r| **r == Rel::Overlap).count() == 2
    }
}

/// `temporal_id` feature 無効時に時間軸ぶんのメモリが本当に消えていることを固定する。
///
/// `t_zoomlevel` / `t_index` を `cfg` で除外し忘れると、時間を使わない場合でも
/// [`FlexId`] 1個あたり8バイト（および走査スタックのメモリ領域）を余分に消費する。
/// 有効時の24バイトは `3軸(4+4+4) + ズーム3 + Tズーム1 + パディング + t_index(8)`。
#[cfg(not(feature = "temporal_id"))]
const _: () = assert!(
    core::mem::size_of::<FlexId>() == 16,
    "temporal_id 無効時の FlexId は空間3軸ぶん（16バイト）でなければならない"
);
#[cfg(feature = "temporal_id")]
const _: () = assert!(
    core::mem::size_of::<FlexId>() == 24,
    "FlexId のサイズが変わった。木の走査スタックに直結するので意図した変更か確認すること"
);

/// FlexId の PartialOrd。最初に食い違う位置で両方が割られていれば、その位置の側で順序が決まる。
/// 重なっている組と、片方だけが割られた位置で先に食い違う組は比較できない（[`None`]）。
impl PartialOrd for FlexId {
    fn partial_cmp(&self, other: &Self) -> Option<core::cmp::Ordering> {
        match self.zorder_rel(other) {
            ZOrderRel::Less => Some(core::cmp::Ordering::Less),
            ZOrderRel::Equal => Some(core::cmp::Ordering::Equal),
            ZOrderRel::Greater => Some(core::cmp::Ordering::Greater),
            ZOrderRel::Overlap { .. } => None,
        }
    }
}
