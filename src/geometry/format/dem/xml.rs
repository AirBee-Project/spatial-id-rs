use alloc::borrow::Cow;
use alloc::string::{String, ToString};
use core::str::FromStr;

use quick_xml::events::Event;
use quick_xml::{Reader, XmlVersion};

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

#[derive(Default)]
struct Values<'a> {
    srs_name: Option<String>,
    lower_corner: Option<Cow<'a, str>>,
    upper_corner: Option<Cow<'a, str>>,
    low: Option<Cow<'a, str>>,
    high: Option<Cow<'a, str>>,
    tuple_list: Option<Cow<'a, str>>,
    order: Option<String>,
    start_point: Option<Cow<'a, str>>,
}

impl<'a> Values<'a> {
    fn text(&mut self, path: &str) -> Option<&mut Option<Cow<'a, str>>> {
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
        let mut reader = Reader::from_str(xml);
        reader.config_mut().expand_empty_elements = true;

        let mut path = String::new();
        let mut values = Values::default();

        loop {
            match reader.read_event().map_err(invalid)? {
                Event::Start(element) => {
                    if !path.is_empty() {
                        path.push('/');
                    }
                    path.push_str(element.local_name().into_inner());

                    let attribute = match path.as_str() {
                        ENVELOPE => Some(("srsName", &mut values.srs_name)),
                        SEQUENCE_RULE => Some(("order", &mut values.order)),
                        _ => None,
                    };

                    if let Some((name, slot)) = attribute
                        && let Some(attribute) = element.try_get_attribute(name).map_err(invalid)?
                    {
                        let value = attribute.normalized_value(XmlVersion::Explicit1_0);
                        *slot = Some(value.map_err(invalid)?.into_owned());
                    }
                }

                Event::End(_) => path.truncate(path.rfind('/').unwrap_or(0)),

                Event::Text(text) => {
                    if let Some(slot) = values.text(&path) {
                        if slot.is_some() {
                            return Err(invalid(format!("{path} has more than one value")));
                        }

                        *slot = Some(text.into_inner());
                    }
                }

                Event::GeneralRef(_) | Event::CData(_) if values.text(&path).is_some() => {
                    return Err(invalid(format!("{path} must be plain text")));
                }

                Event::Eof if !path.is_empty() => {
                    return Err(invalid(format!("document ends inside {path}")));
                }

                Event::Eof => break,

                _ => {}
            }
        }

        let srs_name = required(values.srs_name, "srsName")?;

        if !matches!(srs_name.as_str(), "fguuid:jgd2024.bl" | "fguuid:jgd2011.bl") {
            return Err(invalid(format!("unsupported srsName: {srs_name}")));
        }

        let (south, west) = pair::<f64>(values.lower_corner, "lowerCorner")?;
        let (north, east) = pair::<f64>(values.upper_corner, "upperCorner")?;

        if pair::<usize>(values.low, "low")? != (0, 0) {
            return Err(invalid("low must be 0 0"));
        }

        let (high_x, high_y) = pair::<usize>(values.high, "high")?;
        let size = high_x.checked_add(1).zip(high_y.checked_add(1));
        let Some((width, height, count)) = size.and_then(|(w, h)| Some((w, h, w.checked_mul(h)?)))
        else {
            return Err(invalid("high is too large"));
        };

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

fn pair<T: FromStr>(value: Option<Cow<'_, str>>, name: &str) -> Result<(T, T), Error> {
    let text = required(value, name)?;
    let mut values = text.split_ascii_whitespace().map(str::parse::<T>);

    match (values.next(), values.next(), values.next()) {
        (Some(Ok(first)), Some(Ok(second)), None) => Ok((first, second)),
        _ => Err(invalid(format!("invalid {name}: {text}"))),
    }
}
