//! Save As `.odp` writes charts as embedded ODF chart objects (ODF 1.3 Part 3 §10.4.6 `draw:object`,
//! §11 charts) with their data in a local table, instead of a picture of the chart.

use std::io::{Cursor, Read};
use std::sync::Arc;

use deckcraft_geom::Xfrm;
use deckcraft_model::chart::{Chart, ChartType, Series};
use deckcraft_model::{LayoutType, Presentation, Shape, ShapeId, ShapeKind, defaults};
use deckcraft_pptx::odp_write::{Hooks, export_odp, export_odp_with};

fn chart(kind: ChartType) -> Chart {
    Chart {
        kind,
        title: Some("Sales & costs".into()),
        categories: vec!["North".into(), "South".into(), "East".into()],
        series: vec![
            Series { name: "2025".into(), values: vec![Some(1.5), Some(2.0), Some(3.25)], ..Default::default() },
            Series { name: "2026".into(), values: vec![Some(4.0), None, Some(6.0)], ..Default::default() },
        ],
        legend: Some("r".into()),
        ..Default::default()
    }
}

fn deck(charts: Vec<Chart>) -> Presentation {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    for c in charts {
        let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
        let mut slide = defaults::new_slide(&mut p, layout).expect("slide");
        let id = ShapeId(p.alloc_id().expect("id"));
        slide.shapes.push(Shape {
            id,
            name: "Chart".into(),
            xfrm: Some(Xfrm::new(40.0, 40.0, 480.0, 320.0)),
            kind: ShapeKind::Chart(Box::new(c)),
            ..Default::default()
        });
        p.slides.push(Arc::new(slide));
    }
    p
}

fn entry(bytes: &[u8], name: &str) -> Option<String> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut f = zip.by_name(name).ok()?;
    let mut s = String::new();
    f.read_to_string(&mut s).expect("utf8 entry");
    Some(s)
}

fn names(bytes: &[u8]) -> Vec<String> {
    zip::ZipArchive::new(Cursor::new(bytes)).expect("zip").file_names().map(str::to_string).collect()
}

/// The first start tag `<tag ...>` in `xml`.
fn start_tag<'a>(xml: &'a str, tag: &str) -> Option<&'a str> {
    let open = format!("<{tag} ");
    let i = xml.find(&open).or_else(|| xml.find(&format!("<{tag}>")))?;
    let end = xml[i..].find('>')? + i;
    Some(&xml[i..=end])
}

fn object_content(kind: ChartType) -> String {
    let bytes = export_odp(&deck(vec![chart(kind)])).expect("export");
    entry(&bytes, "Object 1/content.xml").expect("Object 1/content.xml written")
}

#[test]
fn chart_becomes_an_embedded_chart_object_with_manifest_entries() {
    let bytes = export_odp(&deck(vec![chart(ChartType::Column)])).expect("export");
    let content = entry(&bytes, "content.xml").expect("content.xml");
    let obj = start_tag(&content, "draw:object").expect("slide frame holds a draw:object");
    assert!(obj.contains("xlink:href=\"./Object 1\""), "{obj}");
    let all = names(&bytes);
    assert!(all.iter().any(|n| n == "Object 1/content.xml"), "{all:?}");
    assert!(all.iter().any(|n| n == "Object 1/styles.xml"), "{all:?}");
    let manifest = entry(&bytes, "META-INF/manifest.xml").expect("manifest");
    assert!(manifest.contains("manifest:full-path=\"Object 1/\" manifest:media-type=\"application/vnd.oasis.opendocument.chart\""), "{manifest}");
    assert!(manifest.contains("manifest:full-path=\"Object 1/content.xml\""), "{manifest}");
    // No picture of the chart when no picture hook is given, and the chart isn't skipped.
    assert!(!all.iter().any(|n| n.starts_with("Pictures/object")), "{all:?}");
}

#[test]
fn chart_class_follows_the_chart_type() {
    let cases = [
        (ChartType::Column, "chart:bar"),
        (ChartType::Bar, "chart:bar"),
        (ChartType::Line, "chart:line"),
        (ChartType::Area, "chart:area"),
        (ChartType::Pie, "chart:circle"),
        (ChartType::Doughnut, "chart:ring"),
        (ChartType::Radar, "chart:radar"),
        (ChartType::FilledRadar, "chart:filled-radar"),
    ];
    for (kind, class) in cases {
        let xml = object_content(kind);
        let tag = start_tag(&xml, "chart:chart").unwrap_or_else(|| panic!("{kind:?}: no chart:chart"));
        assert!(tag.contains(&format!("chart:class=\"{class}\"")), "{kind:?}: {tag}");
    }
}

#[test]
fn bar_direction_stacking_and_percent_are_plot_area_properties() {
    let props = |kind| {
        let xml = object_content(kind);
        xml.split("<style:chart-properties").skip(1).map(|s| s[..s.find('>').unwrap_or(s.len())].to_string()).collect::<Vec<_>>().join(" ")
    };
    assert!(props(ChartType::Bar).contains("chart:vertical=\"true\""), "{}", props(ChartType::Bar));
    assert!(!props(ChartType::Column).contains("chart:vertical=\"true\""), "{}", props(ChartType::Column));
    assert!(props(ChartType::StackedColumn).contains("chart:stacked=\"true\""), "{}", props(ChartType::StackedColumn));
    assert!(props(ChartType::PercentArea).contains("chart:percentage=\"true\""), "{}", props(ChartType::PercentArea));
}

#[test]
fn local_table_holds_series_names_categories_and_values() {
    let xml = object_content(ChartType::Column);
    let t = xml.find("<table:table ").expect("local table");
    let table = &xml[t..xml[t..].find("</table:table>").expect("table end") + t];
    let pos = |needle: &str| table.find(needle).unwrap_or_else(|| panic!("missing {needle} in {table}"));
    // Header row: the two series names, in order, before the first category.
    assert!(pos("<text:p>2025</text:p>") < pos("<text:p>2026</text:p>"));
    assert!(pos("<text:p>2026</text:p>") < pos("<text:p>North</text:p>"));
    assert!(pos("<text:p>North</text:p>") < pos("<text:p>South</text:p>"));
    assert!(pos("<text:p>South</text:p>") < pos("<text:p>East</text:p>"));
    for v in ["1.5", "2", "3.25", "4", "6"] {
        pos(&format!("office:value-type=\"float\" office:value=\"{v}\""));
    }
    assert_eq!(table.matches("office:value-type=\"float\"").count(), 5, "the missing value has no number: {table}");
    assert_eq!(xml.matches("<chart:series ").count(), 2, "{xml}");
}

#[test]
fn title_is_escaped_and_legend_position_mapped() {
    let xml = object_content(ChartType::Line);
    assert!(xml.contains("<chart:title"), "{xml}");
    assert!(xml.contains("Sales &amp; costs"), "{xml}");
    let legend = start_tag(&xml, "chart:legend").expect("legend");
    assert!(legend.contains("chart:legend-position=\"end\""), "{legend}");
}

#[test]
fn each_chart_gets_its_own_object_and_hook_pictures_become_replacements() {
    let pic = |_: &Presentation, _: &deckcraft_model::Slide, _: &Shape| -> Option<Vec<u8>> { Some(b"\x89PNG\r\n\x1a\nfake".to_vec()) };
    let p = deck(vec![chart(ChartType::Column), chart(ChartType::Pie)]);
    let bytes = export_odp_with(&p, Hooks { picture: Some(&pic), ..Default::default() }).expect("export");
    let all = names(&bytes);
    assert!(all.iter().any(|n| n == "Object 1/content.xml") && all.iter().any(|n| n == "Object 2/content.xml"), "{all:?}");
    assert!(entry(&bytes, "Object 2/content.xml").expect("obj 2").contains("chart:class=\"chart:circle\""));
    assert!(all.iter().any(|n| n == "ObjectReplacements/Object 1"), "{all:?}");
    let content = entry(&bytes, "content.xml").expect("content");
    let f = content.find("xlink:href=\"./Object 1\"").expect("object 1 on a slide");
    let frame = &content[f..f + content[f..].find("</draw:frame>").expect("frame end")];
    assert!(frame.contains("ObjectReplacements/Object 1"), "replacement image in the same frame: {frame}");
}

#[test]
fn unsupported_kinds_keep_the_picture_path() {
    let pic = |_: &Presentation, _: &deckcraft_model::Slide, _: &Shape| -> Option<Vec<u8>> { Some(b"\x89PNG\r\n\x1a\nfake".to_vec()) };
    let bytes = export_odp_with(&deck(vec![chart(ChartType::Surface)]), Hooks { picture: Some(&pic), ..Default::default() }).expect("export");
    let all = names(&bytes);
    assert!(!all.iter().any(|n| n.starts_with("Object ")), "{all:?}");
    assert!(all.iter().any(|n| n.starts_with("Pictures/object")), "{all:?}");
}
