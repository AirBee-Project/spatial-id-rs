use alloc::string::{String, ToString};
use alloc::vec::Vec;

use xmlparser::{ElementEnd, StrSpan, Token, Tokenizer};

use super::Element;
use super::geometry::{Lod, LodSurfaces};
use crate::geometry::Epsilon;
use crate::geometry::format::HoledPolygon;
use crate::{Coordinate, Error, GeometryError, Polygon};

/// 要素の木に入れない名前空間。形状と外観は座標やテクスチャの量が多く、属性ではないため。
const GEOMETRY_NAMESPACES: &[&str] = &[
    "http://www.opengis.net/gml",
    "http://www.opengis.net/citygml/appearance/2.0",
];

/// GML の名前空間のうち、属性として残す要素。
const GML_ATTRIBUTES: &[&str] = &["name", "description"];

/// 地物の型ごとの、要素の木からの属性の作り方。
pub(super) trait Attribute: From<Element> {
    /// 1 件の地物として切り出す要素のローカル名。
    const FEATURES: &'static [&'static str];
}

/// 読んでいる開始タグ。属性を読み終えるまで、要素の名前空間が決まらない。
struct StartTag<'a> {
    prefix: &'a str,
    local: &'a str,
    /// 名前空間の宣言を除いた XML 属性の、名前の接頭辞・ローカル名・書かれたままの値。
    attributes: Vec<(&'a str, &'a str, &'a str)>,
    /// このタグで宣言した名前空間の数。
    declared: usize,
}

/// CityGML を地物 1 件ずつ読み出すパーサ。
pub(super) struct Parser<'a, A> {
    tokens: Tokenizer<'a>,
    tag: Option<StartTag<'a>>,
    /// 開いている要素の接頭辞・ローカル名と、その要素で宣言した名前空間の数。
    open: Vec<(&'a str, &'a str, usize)>,
    /// 宣言されている名前空間の接頭辞と URI。後に宣言したものほど優先する。
    namespaces: Vec<(&'a str, &'a str)>,
    /// 読んでいる地物の、開いている要素。先頭が地物そのもの。
    elements: Vec<Element>,
    /// 木に入れない部分木の中での深さ。0 なら木を組み立てる。
    skip_depth: usize,
    lod: Option<Lod>,
    in_pos_list: bool,
    pos_values: Vec<f64>,
    /// 読んでいる Polygon の外周と内周（穴）。
    rings: Vec<Vec<Coordinate>>,
    lods: LodSurfaces,
    attribute: core::marker::PhantomData<A>,
}

impl<'a, A: Attribute> Parser<'a, A> {
    pub(super) fn new(xml: &'a str) -> Self {
        Self {
            tokens: Tokenizer::from(xml),
            tag: None,
            open: Vec::new(),
            namespaces: Vec::new(),
            elements: Vec::new(),
            skip_depth: 0,
            lod: None,
            in_pos_list: false,
            pos_values: Vec::new(),
            rings: Vec::new(),
            lods: LodSurfaces::default(),
            attribute: core::marker::PhantomData,
        }
    }

    pub(super) fn invalid_xml(err: impl ToString) -> Error {
        GeometryError::InvalidXml {
            message: err.to_string(),
        }
        .into()
    }

    /// XML の字句を 1 つ処理し、地物を読み終えたらそれを返す。
    fn token(&mut self, token: Token<'a>) -> Result<Option<(A, LodSurfaces)>, Error> {
        match token {
            Token::ElementStart { prefix, local, .. } => {
                self.tag = Some(StartTag {
                    prefix: prefix.as_str(),
                    local: local.as_str(),
                    attributes: Vec::new(),
                    declared: 0,
                });
            }
            Token::Attribute {
                prefix,
                local,
                value,
                ..
            } => {
                let tag = self
                    .tag
                    .as_mut()
                    .ok_or_else(|| Self::invalid_xml("attribute outside a tag"))?;
                match (prefix.as_str(), local.as_str()) {
                    ("xmlns", declared) | ("", declared @ "xmlns") => {
                        let declared = if declared == "xmlns" { "" } else { declared };
                        self.namespaces.push((declared, value.as_str()));
                        tag.declared += 1;
                    }
                    (prefix, local) => tag.attributes.push((prefix, local, value.as_str())),
                }
            }
            Token::ElementEnd { end, .. } => return self.element_end(end),
            Token::Text { text } | Token::Cdata { text, .. } => self.text(text),
            _ => {}
        }
        Ok(None)
    }

    fn element_end(&mut self, end: ElementEnd<'a>) -> Result<Option<(A, LodSurfaces)>, Error> {
        let local = match end {
            ElementEnd::Open | ElementEnd::Empty => {
                let tag = self
                    .tag
                    .take()
                    .ok_or_else(|| Self::invalid_xml("unexpected tag end"))?;
                let (prefix, local, declared) = (tag.prefix, tag.local, tag.declared);
                self.start(tag);
                if matches!(end, ElementEnd::Open) {
                    self.open.push((prefix, local, declared));
                    return Ok(None);
                }
                self.namespaces.truncate(self.namespaces.len() - declared);
                local
            }
            ElementEnd::Close(prefix, local) => {
                let Some((open_prefix, open_local, declared)) = self.open.pop() else {
                    return Err(Self::invalid_xml("unexpected end tag"));
                };
                if (open_prefix, open_local) != (prefix.as_str(), local.as_str()) {
                    return Err(Self::invalid_xml(alloc::format!(
                        "expected </{}>, found </{}>",
                        Self::qualified(open_prefix, open_local),
                        Self::qualified(prefix.as_str(), local.as_str()),
                    )));
                }
                self.namespaces.truncate(self.namespaces.len() - declared);
                open_local
            }
        };
        Ok(self.end(local))
    }

    fn start(&mut self, tag: StartTag<'a>) {
        let name = tag.local;
        if self.elements.is_empty() {
            if A::FEATURES.contains(&name) {
                self.lod = None;
                self.lods.clear();
                self.elements.push(Self::element(&tag));
            }
            return;
        }

        if let Some(lod) = Lod::from_element(name.as_bytes()) {
            self.lod = Some(lod);
        } else if name == "Polygon" {
            self.rings.clear();
        } else if name == "posList" {
            self.in_pos_list = true;
            self.pos_values.clear();
        }

        let geometry_ns = self
            .namespaces
            .iter()
            .rev()
            .find(|(prefix, _)| *prefix == tag.prefix)
            .is_some_and(|(_, uri)| GEOMETRY_NAMESPACES.contains(uri));
        if self.skip_depth > 0 || (geometry_ns && !GML_ATTRIBUTES.contains(&name)) {
            self.skip_depth += 1;
        } else {
            self.elements.push(Self::element(&tag));
        }
    }

    fn element(tag: &StartTag) -> Element {
        Element {
            name: Self::qualified(tag.prefix, tag.local),
            attributes: tag
                .attributes
                .iter()
                .map(|&(prefix, local, value)| {
                    // 属性値の正規化: 改行とタブは空白 1 つにする
                    let value = value.replace("\r\n", " ").replace(['\t', '\n', '\r'], " ");
                    (Self::qualified(prefix, local), Self::unescape(&value))
                })
                .collect(),
            ..Element::default()
        }
    }

    /// 接頭辞つきの名前（`uro:buildingID` など）。
    fn qualified(prefix: &str, local: &str) -> String {
        if prefix.is_empty() {
            local.into()
        } else {
            [prefix, ":", local].concat()
        }
    }

    fn text(&mut self, text: StrSpan<'a>) {
        if self.in_pos_list {
            self.pos_values.extend(
                text.split_ascii_whitespace()
                    .filter_map(|v| v.parse::<f64>().ok()),
            );
        } else if self.skip_depth == 0
            && let Some(element) = self.elements.last_mut()
        {
            element.text.push_str(&Self::unescape(&text));
        }
    }

    /// 文字参照と XML の定義済み実体だけを展開する。PLATEAU は DTD で実体を定義しないため。
    fn unescape(raw: &str) -> String {
        let mut out = String::with_capacity(raw.len());
        let mut rest = raw;
        while let Some(amp) = rest.find('&') {
            out.push_str(&rest[..amp]);
            rest = &rest[amp..];
            let resolved = rest
                .find(';')
                .and_then(|end| Some((end, Self::reference(&rest[1..end])?)));
            match resolved {
                Some((end, c)) => {
                    out.push(c);
                    rest = &rest[end + 1..];
                }
                None => {
                    out.push('&');
                    rest = &rest[1..];
                }
            }
        }
        out.push_str(rest);
        out
    }

    /// `&` と `;` の間の参照が表す文字。
    fn reference(name: &str) -> Option<char> {
        match name {
            "lt" => Some('<'),
            "gt" => Some('>'),
            "amp" => Some('&'),
            "apos" => Some('\''),
            "quot" => Some('"'),
            _ => {
                let code = match name.strip_prefix("#x") {
                    Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                    None => name.strip_prefix('#')?.parse().ok()?,
                };
                char::from_u32(code)
            }
        }
    }

    fn end(&mut self, local_name: &str) -> Option<(A, LodSurfaces)> {
        if self.elements.is_empty() {
            return None;
        }

        if Lod::from_element(local_name.as_bytes()).is_some() {
            self.lod = None;
        } else if local_name == "posList" {
            self.in_pos_list = false;
            self.push_ring();
        } else if local_name == "Polygon" {
            self.push_polygon();
        }

        if self.skip_depth > 0 {
            self.skip_depth -= 1;
            return None;
        }
        let mut element = self.elements.pop()?;
        element.close();
        match self.elements.last_mut() {
            Some(parent) => {
                if !element.is_empty() {
                    parent.children.push(element);
                }
                None
            }
            None => Some((A::from(element), core::mem::take(&mut self.lods))),
        }
    }

    fn push_ring(&mut self) {
        if self.lod.is_none() {
            return;
        }
        // EPSG:6697 の座標順は 緯度 経度 標高。空間IDも標高を基準とするので、そのまま使う。
        let points = self
            .pos_values
            .as_chunks::<3>()
            .0
            .iter()
            .filter_map(|&[lat, lon, alt]| Coordinate::new(lat, lon, alt).ok())
            .collect();
        self.rings.push(points);
    }

    /// 最初のリングが外周、残りが穴。面として無効なリングは使わない。
    fn push_polygon(&mut self) {
        let Some(lod) = self.lod else { return };
        let mut rings = core::mem::take(&mut self.rings)
            .into_iter()
            .map(Polygon::new);
        let Some(Ok(outer)) = rings.next() else {
            return;
        };
        let holes: Vec<Polygon> = rings.filter_map(Result::ok).collect();
        // 実データの穴は外周の平面から 0.2 mm ほどずれるので、既定の許容誤差（1 µm）では収まりと判定されない
        let epsilon = Epsilon::from_meters(1e-3).expect("1 mm は有効な許容誤差");
        // 外周からはみ出す穴などがあれば、穴のない面として覆い、覆い漏れを避ける
        let polygon = HoledPolygon::new_epsilon(outer.clone(), holes, epsilon)
            .unwrap_or_else(|_| HoledPolygon::from_exterior(outer));
        self.lods.push(lod, polygon);
    }
}

impl<A: Attribute> Iterator for Parser<'_, A> {
    type Item = Result<(A, LodSurfaces), Error>;

    fn next(&mut self) -> Option<Self::Item> {
        while let Some(token) = self.tokens.next() {
            match token.map_err(Self::invalid_xml).and_then(|t| self.token(t)) {
                Ok(None) => {}
                Ok(Some(item)) => return Some(Ok(item)),
                Err(err) => {
                    // 以降は何も返さないよう、残りの字句を捨てる
                    self.tokens = Tokenizer::from("");
                    return Some(Err(err));
                }
            }
        }
        None
    }
}
