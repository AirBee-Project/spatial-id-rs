use alloc::vec::Vec;

use crate::{
    Coordinate, CoverRangeIds, CoverSingleIds, Error, GeometryError, Point, RangeId, SingleId,
    SpatialIdMap,
};

#[cfg(test)]
mod tests;

/// 数値標高モデル（DEM）。経緯度の範囲を格子に分け、DEM構成点ごとに標高を持つ。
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

    /// 西から `col` 本目と北から `row` 本目の標高 `alt` の `SingleId`。
    fn single_id_from_row_col(
        &self,
        col: usize,
        row: usize,
        alt: f64,
        z: u8,
    ) -> Result<SingleId, Error> {
        Coordinate::new(
            self.north + (self.south - self.north) * (row as f64 / self.height as f64),
            self.west + (self.east - self.west) * (col as f64 / self.width as f64),
            alt,
        )?
        .single_id(z)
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
        let z = z.into();
        let value = f(());

        let ids = self
            .altitudes
            .iter()
            .enumerate()
            .filter_map(|(index, alt)| Some((index, (*alt)?)))
            .map(|(index, alt)| {
                let (col, row) = (index % self.width, index / self.width);
                let north_west = self.single_id_from_row_col(col, row, alt, z)?;
                let south_east = self.single_id_from_row_col(col + 1, row + 1, alt, z)?;

                RangeId::new(
                    z,
                    north_west.f(),
                    [north_west.x(), south_east.x()],
                    [north_west.y(), south_east.y()],
                )
            })
            .collect::<Result<Vec<_>, Error>>()?;

        Ok(ids.into_iter().map(move |id| (id, value.clone())))
    }
}
