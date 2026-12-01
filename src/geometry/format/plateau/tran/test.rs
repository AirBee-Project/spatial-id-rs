use alloc::string::String;

use super::super::test::city_model;
use super::{TranClass, TranFile, TranFunction};

pub(in super::super) fn road(id: &str, attributes: &str, traffic_area: &str) -> String {
    format!(
        r#"<core:cityObjectMember><tran:Road gml:id="{id}">
            {attributes}
            <tran:lod1MultiSurface><gml:MultiSurface><gml:surfaceMember>
                <gml:Polygon><gml:exterior><gml:LinearRing><gml:posList>35 139 0 35 139.0001 0 35.0001 139.0001 0 35.0001 139 0 35 139 0</gml:posList></gml:LinearRing></gml:exterior>
                <gml:interior><gml:LinearRing><gml:posList>35.00002 139.00002 0 35.00002 139.00008 0 35.00008 139.00008 0 35.00008 139.00002 0 35.00002 139.00002 0</gml:posList></gml:LinearRing></gml:interior></gml:Polygon>
            </gml:surfaceMember></gml:MultiSurface></tran:lod1MultiSurface>
            {traffic_area}
        </tran:Road></core:cityObjectMember>"#
    )
}

#[test]
fn tran_reads_road_and_keeps_parent_attributes() {
    let traffic_area = r#"<tran:trafficArea><tran:TrafficArea gml:id="ta">
        <tran:function>歩道</tran:function>
        <tran:lod3MultiSurface><gml:MultiSurface><gml:surfaceMember>
            <gml:Polygon><gml:exterior><gml:LinearRing><gml:posList>35 139 0 35 139.00002 0 35.00002 139.00002 0 35 139 0</gml:posList></gml:LinearRing></gml:exterior></gml:Polygon>
        </gml:surfaceMember></gml:MultiSurface></tran:lod3MultiSurface>
    </tran:TrafficArea></tran:trafficArea>"#;
    let file: TranFile = city_model(&road(
        "r1",
        "<tran:class>市町村道</tran:class><tran:function>車道</tran:function>",
        traffic_area,
    ))
    .parse()
    .unwrap();

    let roads = &file.transportations;
    assert_eq!(roads.len(), 1);
    assert_eq!(roads[0].attribute.gml_id, "r1");
    assert_eq!(roads[0].attribute.class, Some(TranClass::MunicipalRoad));
    assert_eq!(roads[0].attribute.function, Some(TranFunction::Carriageway));
    // LOD3 の TrafficArea の面だけが使われる。
    assert_eq!(roads[0].surfaces.len(), 1);
    assert_eq!(roads[0].surfaces[0].vertices().len(), 3);
}

#[test]
fn tran_keeps_traffic_area_attributes() {
    let traffic_area = r#"<tran:trafficArea><tran:TrafficArea gml:id="ta">
        <tran:function codeSpace="ta">2000</tran:function>
    </tran:TrafficArea></tran:trafficArea>"#;
    let file: TranFile = city_model(&road(
        "r1",
        "<tran:function>1</tran:function>",
        traffic_area,
    ))
    .parse()
    .unwrap();

    let attribute = &file.transportations[0].attribute;
    assert_eq!(attribute.function, Some(TranFunction::Other("1".into())));
    let area = attribute
        .element
        .get(&["trafficArea", "TrafficArea"])
        .unwrap();
    assert_eq!(area.attribute("id"), Some("ta"));
    assert_eq!(area.get(&["function"]).unwrap().text, "2000");
    assert!(attribute.element.get(&["lod1MultiSurface"]).is_none());
}
