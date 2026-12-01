use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::str::FromStr;

use xmlparser::{ElementEnd, Token, Tokenizer};

use super::Dem;
use crate::{Error, GeometryError};

const ENVELOPE: &str = "Dataset/DEM/coverage/boundedBy/Envelope";
const LOWER_CORNER: &str = "Dataset/DEM/coverage/boundedBy/Envelope/lowerCorner";
const UPPER_CORNER: &str = "Dataset/DEM/coverage/boundedBy/Envelope/upperCorner";
const LOW: &str = "Dataset/DEM/coverage/gridDomain/Grid/limits/GridEnvelope/low";
const HIGH: &str = "Dataset/DEM/coverage/gridDomain/Grid/limits/GridEnvelope/high";
const TUPLE_LIST: &str = "Dataset/DEM/coverage/rangeSet/DataBlock/tupleList";
const SEQUENCE_RULE: &str = "Dataset/DEM/coverage/coverageFunction/GridFunction/sequenceRule";
const START_POINT: &str = "Dataset/DEM/coverage/coverageFunction/GridFunction/startPoint";

const NO_ALTITUDE: f64 = -9999.0;

/// 読み込む格子の DEM 構成点の上限。
///
/// 基盤地図情報ダウンロードデータファイル仕様書第5.3版に基づいて上限を設定。
/// ファイル: https://service.gsi.go.jp/kiban/contents/screen/basismap/documents/FGD_DLFileSpecV5.3.pdf
const MAX_POINTS: usize = 1125 * 750;

#[derive(Default)]
struct Values<'a> {
    srs_name: Option<&'a str>,
    lower_corner: Option<&'a str>,
    upper_corner: Option<&'a str>,
    low: Option<&'a str>,
    high: Option<&'a str>,
    tuple_list: Option<&'a str>,
    order: Option<&'a str>,
    start_point: Option<&'a str>,
}

impl<'a> Values<'a> {
    fn text(&mut self, path: &str) -> Option<&mut Option<&'a str>> {
        Some(match path {
            LOWER_CORNER => &mut self.lower_corner,
            UPPER_CORNER => &mut self.upper_corner,
            LOW => &mut self.low,
            HIGH => &mut self.high,
            TUPLE_LIST => &mut self.tuple_list,
            START_POINT => &mut self.start_point,
            _ => return None,
        })
    }
}

/// 基盤地図情報（数値標高モデル）の XML を読み込む。
///
/// XML として読めない場合と、数値標高モデルとして読み取れない場合は [`GeometryError::InvalidXml`] を返す。
impl FromStr for Dem {
    type Err = Error;

    fn from_str(xml: &str) -> Result<Self, Self::Err> {
        // 開いている要素の接頭辞とローカル名。終了タグとの照合に使う。
        let mut open: Vec<(&str, &str)> = Vec::new();
        // 開いている要素のローカル名を `/` でつないだもの。
        let mut path = String::new();
        let mut values = Values::default();

        for token in Tokenizer::from(xml) {
            match token.map_err(invalid)? {
                Token::ElementStart { prefix, local, .. } => {
                    if !path.is_empty() {
                        path.push('/');
                    }
                    path.push_str(local.as_str());
                    open.push((prefix.as_str(), local.as_str()));
                }

                Token::Attribute {
                    prefix,
                    local,
                    value,
                    ..
                } => match (path.as_str(), prefix.as_str(), local.as_str()) {
                    (ENVELOPE, "", "srsName") => values.srs_name = Some(value.as_str()),
                    (SEQUENCE_RULE, "", "order") => values.order = Some(value.as_str()),
                    _ => {}
                },

                Token::ElementEnd {
                    end: ElementEnd::Open,
                    ..
                } => {}

                Token::ElementEnd { end, span } => {
                    let opened = open.pop();

                    // xmlparser は開始タグと終了タグの対応を調べない
                    if let ElementEnd::Close(prefix, local) = end
                        && opened != Some((prefix.as_str(), local.as_str()))
                    {
                        return Err(invalid(format!("unexpected end tag: {}", span.as_str())));
                    }

                    path.truncate(path.rfind('/').unwrap_or(0));
                }

                Token::Text { text } => {
                    if let Some(slot) = values.text(&path) {
                        if slot.is_some() {
                            return Err(invalid(format!("{path} has more than one value")));
                        }

                        *slot = Some(text.as_str());
                    }
                }

                Token::Cdata { .. } if values.text(&path).is_some() => {
                    return Err(invalid(format!("{path} must be plain text")));
                }

                _ => {}
            }
        }

        // xmlparser は要素を閉じないまま文書が終わってもエラーにしない
        if !path.is_empty() {
            return Err(invalid(format!("document ends inside {path}")));
        }

        let srs_name = required(values.srs_name, "srsName")?;

        if !matches!(srs_name, "fguuid:jgd2024.bl" | "fguuid:jgd2011.bl") {
            return Err(invalid(format!("unsupported srsName: {srs_name}")));
        }

        let (south, west) = pair::<f64>(values.lower_corner, "lowerCorner")?;
        let (north, east) = pair::<f64>(values.upper_corner, "upperCorner")?;

        if pair::<usize>(values.low, "low")? != (0, 0) {
            return Err(invalid("low must be 0 0"));
        }

        let (high_x, high_y) = pair::<usize>(values.high, "high")?;
        let (width, height) = (high_x.saturating_add(1), high_y.saturating_add(1));
        let count = width.saturating_mul(height);

        if count > MAX_POINTS {
            return Err(invalid(format!("grid has more than {MAX_POINTS} points")));
        }

        let order = required(values.order, "order")?;

        if order != "+x-y" {
            return Err(invalid(format!("unsupported order: {order}")));
        }

        let (start_x, start_y) = pair::<usize>(values.start_point, "startPoint")?;

        if start_x >= width || start_y >= height {
            return Err(invalid("startPoint is outside the grid"));
        }

        let tuple_list = required(values.tuple_list, "tupleList")?;
        let mut tuples = tuple_list.split_ascii_whitespace();
        let mut altitudes = vec![None; count];

        for (slot, tuple) in altitudes[start_y * width + start_x..]
            .iter_mut()
            .zip(&mut tuples)
        {
            let altitude = tuple
                .split_once(',')
                .and_then(|(_, altitude)| altitude.parse::<f64>().ok())
                .ok_or_else(|| invalid(format!("invalid tuple: {tuple}")))?;

            *slot = (altitude != NO_ALTITUDE).then_some(altitude);
        }

        if tuples.next().is_some() {
            return Err(invalid("tupleList has more values than the grid holds"));
        }

        Dem::new(south, west, north, east, width, height, altitudes)
    }
}

fn invalid(message: impl ToString) -> Error {
    GeometryError::InvalidXml {
        message: message.to_string(),
    }
    .into()
}

fn required<T>(value: Option<T>, name: &str) -> Result<T, Error> {
    value.ok_or_else(|| invalid(format!("{name} is missing")))
}

fn pair<T: FromStr>(value: Option<&str>, name: &str) -> Result<(T, T), Error> {
    let text = required(value, name)?;
    let mut values = text.split_ascii_whitespace().map(str::parse::<T>);

    match (values.next(), values.next(), values.next()) {
        (Some(Ok(first)), Some(Ok(second)), None) => Ok((first, second)),
        _ => Err(invalid(format!("invalid {name}: {text}"))),
    }
}
