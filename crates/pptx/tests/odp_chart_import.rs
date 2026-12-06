//! OpenDocument (.odp) import: a `draw:frame` holding a `draw:object` chart (ODF 1.3 Part 3 §11)
//! opens as an editable chart built from the embedded object's local data table; chart classes we
//! don't convert, and broken objects, open as the frame's replacement picture as before.

use std::io::{Cursor, Write};

use deckcraft_model::chart::ChartType;
use deckcraft_model::{Chart, Presentation, ShapeKind};
use zip::write::SimpleFileOptions;

const PNG: &[u8] = &[
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01,
    0x08, 0x06, 0x00, 0x00, 0x00, 0x1f, 0x15, 0xc4, 0x89, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0xf8, 0xcf, 0xc0, 0xf0,
    0x1f, 0x00, 0x05, 0x00, 0x01, 0xff, 0x89, 0x99, 0x3d, 0x1d, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
];

const NS: &str = r##"xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:style="urn:oasis:names:tc:opendocument:xmlns:style:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" xmlns:draw="urn:oasis:names:tc:opendocument:xmlns:drawing:1.0" xmlns:fo="urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0" xmlns:svg="urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0" xmlns:presentation="urn:oasis:names:tc:opendocument:xmlns:presentation:1.0" xmlns:xlink="http://www.w3.org/1999/xlink" xmlns:chart="urn:oasis:names:tc:opendocument:xmlns:chart:1.0" xmlns:table="urn:oasis:names:tc:opendocument:xmlns:table:1.0""##;

/// The local data table: categories in column A, series "North" in B and "South" in C.
const TABLE: &str = r#"<table:table table:name="local-table"><table:table-header-rows><table:table-row><table:table-cell><text:p/></table:table-cell><table:table-cell office:value-type="string"><text:p>North</text:p></table:table-cell><table:table-cell office:value-type="string"><text:p>South</text:p></table:table-cell></table:table-row></table:table-header-rows><table:table-rows><table:table-row><table:table-cell office:value-type="string"><text:p>Q1</text:p></table:table-cell><table:table-cell office:value-type="float" office:value="10"><text:p>10</text:p></table:table-cell><table:table-cell office:value-type="float" office:value="4.5"><text:p>4.5</text:p></table:table-cell></table:table-row><table:table-row><table:table-cell office:value-type="string"><text:p>Q2</text:p></table:table-cell><table:table-cell office:value-type="float" office:value="20"><text:p>20</text:p></table:table-cell><table:table-cell/></table:table-row><table:table-row><table:table-cell office:value-type="string"><text:p>Q3</text:p></table:table-cell><table:table-cell office:value-type="float" office:value="30"><text:p>30</text:p></table:table-cell><table:table-cell office:value-type="float" office:value="7"><text:p>7</text:p></table:table-cell></table:table-row></table:table-rows></table:table>"#;

/// An embedded chart object's content.xml: `class` on chart:chart, `props` on the plot area's
/// style:chart-properties, `extra` inside the chart before the plot area (title, legend).
fn chart_object(class: &str, props: &str, extra: &str) -> String {
    format!(
        r##"<?xml version="1.0"?><office:document-content {NS}><office:automatic-styles><style:style style:name="pa" style:family="chart"><style:chart-properties {props}/></style:style></office:automatic-styles><office:body><office:chart><chart:chart svg:width="8cm" svg:height="6cm" chart:class="{class}">{extra}<chart:plot-area chart:style-name="pa"><chart:axis chart:dimension="x" chart:name="primary-x"><chart:categories table:cell-range-address="local-table.A2:A4"/></chart:axis><chart:axis chart:dimension="y" chart:name="primary-y"/><chart:series chart:values-cell-range-address="local-table.B2:B4" chart:label-cell-address="local-table.B1"/><chart:series chart:values-cell-range-address="local-table.$C$2:.$C$4" chart:label-cell-address="local-table.C1"/></chart:plot-area>{TABLE}</chart:chart></office:chart></office:body></office:document-content>"##
    )
}

/// One slide with one chart frame (object + replacement picture); `object` is the embedded
/// content.xml or None for a frame whose object part is missing.
fn odp(object: Option<&str>) -> Vec<u8> {
    let content = format!(
        r##"<?xml version="1.0"?><office:document-content {NS}><office:body><office:presentation><draw:page draw:name="One"><draw:frame draw:name="Chart 1" svg:x="1cm" svg:y="2cm" svg:width="8cm" svg:height="6cm"><draw:object xlink:href="./Object 1" xlink:type="simple"/><draw:image xlink:href="./ObjectReplacements/Object 1" xlink:type="simple"/></draw:frame></draw:page></office:presentation></office:body></office:document-content>"##
    );
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let stored = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    z.start_file("mimetype", stored).expect("start");
    z.write_all(b"application/vnd.oasis.opendocument.presentation").expect("write");
    z.start_file("content.xml", stored).expect("start");
    z.write_all(content.as_bytes()).expect("write");
    if let Some(obj) = object {
        z.start_file("Object 1/content.xml", stored).expect("start");
        z.write_all(obj.as_bytes()).expect("write");
    }
    z.start_file("ObjectReplacements/Object 1", stored).expect("start");
    z.write_all(PNG).expect("write");
    z.finish().expect("finish").into_inner()
}

fn open(bytes: &[u8]) -> Presentation {
    deckcraft_pptx::import_odp(bytes).expect("import")
}

/// The only slide's chart, panicking with the shape kinds when there is none.
fn chart(p: &Presentation) -> Chart {
    let s = p.slides.first().expect("a slide");
    let kinds: Vec<_> = s.shapes.iter().map(|sh| sh.kind_name()).collect();
    s.shapes
        .iter()
        .find_map(|sh| match &sh.kind {
            ShapeKind::Chart(c) => Some((**c).clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no chart shape; shapes: {kinds:?}"))
}

fn pictures(p: &Presentation) -> usize {
    p.slides[0].shapes.iter().filter(|sh| matches!(sh.kind, ShapeKind::Picture { .. })).count()
}

#[test]
fn a_column_chart_opens_with_its_data_title_and_legend() {
    let obj = chart_object("chart:bar", "", r#"<chart:title><text:p>Sales</text:p></chart:title><chart:legend chart:legend-position="end"/>"#);
    let p = open(&odp(Some(&obj)));
    let c = chart(&p);
    assert_eq!(c.kind, ChartType::Column);
    assert_eq!(c.title.as_deref(), Some("Sales"));
    assert_eq!(c.legend.as_deref(), Some("r"));
    assert_eq!(c.categories, ["Q1", "Q2", "Q3"]);
    assert_eq!(c.series.len(), 2);
    assert_eq!(c.series[0].name, "North");
    assert_eq!(c.series[0].values, [Some(10.0), Some(20.0), Some(30.0)]);
    assert_eq!(c.series[1].name, "South");
    assert_eq!(c.series[1].values, [Some(4.5), None, Some(7.0)]);
    // The replacement picture is not kept beside the chart.
    assert_eq!(pictures(&p), 0);
    // The chart sits where the frame is (1 cm = 28.3465 pt).
    let x = p.slides[0].shapes[0].xfrm.expect("xfrm");
    assert!((x.x - 28.3465).abs() < 0.01 && (x.y - 56.693).abs() < 0.01, "{x:?}");
}

#[test]
fn plot_area_properties_pick_the_bar_variant() {
    let cases = [
        ("chart:bar", r#"chart:vertical="true""#, ChartType::Bar),
        ("chart:bar", r#"chart:vertical="true" chart:stacked="true""#, ChartType::StackedBar),
        ("chart:bar", r#"chart:percentage="true""#, ChartType::PercentColumn),
        ("chart:bar", r#"chart:stacked="true""#, ChartType::StackedColumn),
        ("chart:line", "", ChartType::Line),
        ("chart:line", r#"chart:symbol-type="automatic""#, ChartType::LineMarkers),
        ("chart:area", r#"chart:stacked="true""#, ChartType::StackedArea),
        ("chart:circle", "", ChartType::Pie),
        ("chart:ring", "", ChartType::Doughnut),
        ("chart:radar", "", ChartType::Radar),
        ("chart:filled-radar", "", ChartType::FilledRadar),
    ];
    for (class, props, want) in cases {
        let c = chart(&open(&odp(Some(&chart_object(class, props, "")))));
        assert_eq!(c.kind, want, "{class} {props}");
        assert!(c.title.is_none(), "{class}: no chart:title means no title");
        assert!(c.legend.is_none(), "{class}: no chart:legend means no legend");
    }
}

#[test]
fn a_chart_class_we_dont_convert_opens_as_its_replacement_picture() {
    let p = open(&odp(Some(&chart_object("chart:stock", "", ""))));
    assert!(!p.slides[0].shapes.iter().any(|sh| matches!(sh.kind, ShapeKind::Chart(_))));
    assert_eq!(pictures(&p), 1);
}

#[test]
fn a_missing_or_broken_object_opens_as_its_replacement_picture() {
    for obj in [None, Some("<office:document-content><unclosed"), Some("<?xml version=\"1.0\"?><x/>")] {
        let p = open(&odp(obj));
        assert_eq!(pictures(&p), 1, "{obj:?}");
        assert!(!p.slides[0].shapes.iter().any(|sh| matches!(sh.kind, ShapeKind::Chart(_))), "{obj:?}");
    }
}

#[test]
fn a_scatter_chart_takes_its_x_values_from_the_domain() {
    let obj = format!(
        r##"<?xml version="1.0"?><office:document-content {NS}><office:body><office:chart><chart:chart chart:class="chart:scatter"><chart:plot-area><chart:axis chart:dimension="x"/><chart:axis chart:dimension="y"/><chart:series chart:values-cell-range-address="local-table.C2:C4" chart:label-cell-address="local-table.C1"><chart:domain table:cell-range-address="local-table.B2:B4"/></chart:series></chart:plot-area>{TABLE}</chart:chart></office:chart></office:body></office:document-content>"##
    );
    let c = chart(&open(&odp(Some(&obj))));
    assert_eq!(c.kind, ChartType::Scatter);
    assert_eq!(c.series.len(), 1);
    assert_eq!(c.series[0].name, "South");
    assert_eq!(c.series[0].x_values, [Some(10.0), Some(20.0), Some(30.0)]);
    assert_eq!(c.series[0].values, [Some(4.5), None, Some(7.0)]);
}
