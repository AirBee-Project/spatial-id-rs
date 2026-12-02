//! 数値標高モデルのサンプル（`assets/dem`）のスナップショット。

use alloc::string::{String, ToString};
use alloc::vec::Vec;
use std::fs;

use insta::glob;

use super::Dem;
use crate::CoverRangeIds;

const Z: u8 = 23;

#[test]
fn dem_range() {
    glob!("../../../../../assets/dem", "*.xml", |path| {
        let dem: Dem = fs::read_to_string(path).unwrap().parse().unwrap();
        let mut ids: Vec<String> = dem
            .cover_range_ids(Z)
            .unwrap()
            .map(|id| id.to_string())
            .collect();

        ids.sort();

        insta::assert_snapshot!(ids.join(",\n"));
    });
}
