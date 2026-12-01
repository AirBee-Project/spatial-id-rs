use alloc::vec::Vec;

use crate::{
    Coordinate, CoverRangeIds, CoverSingleIds, Error, GeometryError, Point, RangeId, SingleId,
    SpatialIdMap, ZoomLevel,
};

#[cfg(all(test, feature = "std"))]
mod sample_test;
#[cfg(test)]
mod tests;
mod xml;

/// 数値標高モデル（DEM）。経緯度の範囲を格子に分け、DEM構成点ごとに標高を持つ。
///
/// 国土地理院の[基盤地図情報ダウンロードサービス](https://service.gsi.go.jp/kiban/)から、数値標高モデルの XML を入手できる。
/// ダウンロードは無償だが、利用者登録が必要である。ZIP を展開した XML を 1 ファイルずつ [`str::parse`] に渡して読み込む。
// ```
// let dem = Dem::new(35.0, 139.0, 35.0002, 139.0004, 2, 2, altitudes).unwrap();
// let ids: Vec<_> = dem.cover_range_ids(25).unwrap().collect();
// ```
#[derive(Debug, PartialEq)]
pub struct Dem {
    south: f64,
    west: f64,
    north: f64,
    east: f64,
    width: usize,
    height: usize,
    /// 北西端から、西から東、北から南の順に並ぶ標高。標高を持たないものは `None`。
    altitudes: Vec<Option<f64>>,
}

impl Dem {
    /// 範囲の南西端と北東端の緯度・経度、格子の大きさ、標高から `Dem` を作る。
    pub fn new(
        south: f64,
        west: f64,
        north: f64,
        east: f64,
        width: usize,
        height: usize,
        altitudes: impl IntoIterator<Item = Option<f64>>,
    ) -> Result<Self, Error> {
        Coordinate::new(south, west, 0.0)?;
        Coordinate::new(north, east, 0.0)?;

        let altitudes: Vec<_> = altitudes.into_iter().collect();

        if width.checked_mul(height) != Some(altitudes.len()) {
            return Err(GeometryError::DemSizeMismatch {
                width,
                height,
                count: altitudes.len(),
            }
            .into());
        }

        Ok(Self {
            south: south.min(north),
            west: west.min(east),
            north: south.max(north),
            east: west.max(east),
            width,
            height,
            altitudes,
        })
    }

    /// 西から `col` 本目の境界が入る X インデックス。
    fn x(&self, col: usize, z: ZoomLevel) -> Result<u32, Error> {
        let lon = self.west + (self.east - self.west) * (col as f64 / self.width as f64);

        Ok(Coordinate::new(self.north, lon, 0.0)?.single_id(z)?.x())
    }

    /// 北から `row` 本目の境界が入る Y インデックス。
    fn y(&self, row: usize, z: ZoomLevel) -> Result<u32, Error> {
        let lat = self.north + (self.south - self.north) * (row as f64 / self.height as f64);

        Ok(Coordinate::new(lat, self.west, 0.0)?.single_id(z)?.y())
    }

    /// 標高を持つ DEM構成点が覆う範囲。同じ行で隣り合い、F が等しい DEM構成点は 1 つにまとめる。
    fn range_ids(&self, z: u8) -> Result<Vec<RangeId>, Error> {
        let z = ZoomLevel::new(z)?;
        let mut ids = Vec::new();

        if self.altitudes.is_empty() {
            return Ok(ids);
        }

        let xs = (0..=self.width)
            .map(|col| self.x(col, z))
            .collect::<Result<Vec<_>, _>>()?;
        let ys = (0..=self.height)
            .map(|row| self.y(row, z))
            .collect::<Result<Vec<_>, _>>()?;

        let scale = libm::ldexp(1.0, i32::from(z.get()) - 25);
        let f_index = |alt: f64| -> Result<i32, Error> {
            Coordinate::new(self.north, self.west, alt)?;

            Ok((libm::floor(alt * scale) as i32).min(z.f_max()))
        };

        for (row, altitudes) in self.altitudes.chunks(self.width).enumerate() {
            let y = [ys[row], ys[row + 1]];
            let mut run: Option<(i32, usize)> = None;

            for col in 0..=self.width {
                let f = match altitudes.get(col) {
                    Some(&Some(alt)) => Some(f_index(alt)?),
                    _ => None,
                };

                if run.map(|(f, _)| f) == f {
                    continue;
                }

                if let Some((f, west)) = run {
                    ids.push(RangeId::new(z, f, [xs[west], xs[col]], y)?);
                }

                run = f.map(|f| (f, col));
            }
        }

        Ok(ids)
    }
}

impl CoverSingleIds for Dem {
    type Value<'a> = ();

    fn cover_single_ids_with<'a, V, F>(
        &'a self,
        z: impl Into<u8>,
        f: F,
    ) -> Result<impl Iterator<Item = (SingleId, V)> + 'a, Error>
    where
        V: Clone + 'a,
        F: FnMut(Self::Value<'a>) -> V + 'a,
    {
        Ok(self
            .cover_range_ids_with(z.into(), f)?
            .flat_map(|(id, value)| id.single_ids().map(move |id| (id, value.clone()))))
    }

    fn cover_map_with<'a, V, F>(&'a self, z: impl Into<u8>, f: F) -> Result<SpatialIdMap<V>, Error>
    where
        V: PartialEq + Clone + Send + Sync + 'a,
        F: FnMut(Self::Value<'a>) -> V + 'a,
    {
        let mut map = SpatialIdMap::new();

        for (id, value) in self.cover_range_ids_with(z, f)? {
            map.insert(id, value);
        }

        Ok(map)
    }
}

impl CoverRangeIds for Dem {
    fn cover_range_ids_with<'a, V, F>(
        &'a self,
        z: impl Into<u8>,
        mut f: F,
    ) -> Result<impl Iterator<Item = (RangeId, V)> + 'a, Error>
    where
        V: Clone + 'a,
        F: FnMut(Self::Value<'a>) -> V + 'a,
    {
        let value = f(());
        let ids = self.range_ids(z.into())?;

        Ok(ids.into_iter().map(move |id| (id, value.clone())))
    }
}
