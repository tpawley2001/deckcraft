//! A category axis' label distance (`c:catAx/c:lblOffset`, ECMA-376 Part 1 §21.2.2.94) is kept: a chart
//! the app writes from its model saves the kept value (absent: 100), and reading clamps it to 0..=1000.

use std::io::{Cursor, Read};
use std::sync::Arc;

use deckcraft_geom::Xfrm;
use deckcraft_model::chart::{Chart, ChartType};
use deckcraft_model::{LayoutType, Presentation, Shape, ShapeId, ShapeKind, defaults};

fn chart_deck(offset: Option<u32>) -> Presentation {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let mut slide = defaults::new_slide(&mut p, layout).expect("slide");
    let mut shape =
        Shape { id: ShapeId(p.alloc_id().expect("id")), name: "Chart".into(), xfrm: Some(Xfrm::new(40.0, 40.0, 480.0, 320.0)), ..Default::default() };
    let mut chart = Chart::sample(ChartType::Column);
    chart.cat_label_offset = offset;
    shape.kind = ShapeKind::Chart(Box::new(chart));
    slide.shapes.push(shape);
    p.slides.push(Arc::new(slide));
    p
}

fn chart_xml(bytes: &[u8]) -> String {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let names: Vec<String> = zip.file_names().map(str::to_string).collect();
    let name = names.iter().find(|n| n.starts_with("ppt/charts/chart") && n.ends_with(".xml") && !n.contains("_rels")).expect("a chart part").clone();
    let mut s = String::new();
    zip.by_name(&name).expect("part").read_to_string(&mut s).expect("read");
    s
}

fn chart_of(p: &Presentation) -> &Chart {
    p.slides[0]
        .shapes
        .iter()
        .find_map(|s| match &s.kind {
            ShapeKind::Chart(c) => Some(c.as_ref()),
            _ => None,
        })
        .expect("a chart")
}

#[test]
fn a_model_offset_is_written_and_read_back() {
    let bytes = deckcraft_pptx::export(&chart_deck(Some(420))).expect("export");
    let xml = chart_xml(&bytes);
    assert!(xml.contains(r#"<c:lblOffset val="420"/>"#), "the kept offset is written: {xml}");
    let p = deckcraft_pptx::import(&bytes).expect("import");
    assert_eq!(chart_of(&p).cat_label_offset, Some(420));
}

#[test]
fn no_offset_writes_the_default() {
    let xml = chart_xml(&deckcraft_pptx::export(&chart_deck(None)).expect("export"));
    assert!(xml.contains(r#"<c:lblOffset val="100"/>"#), "absent writes 100: {xml}");
}

#[test]
fn an_out_of_range_offset_is_clamped_on_read() {
    let bytes = deckcraft_pptx::export(&chart_deck(None)).expect("export");
    let xml = chart_xml(&bytes).replace(r#"<c:lblOffset val="100"/>"#, r#"<c:lblOffset val="5000"/>"#);
    let mut zip = zip::ZipArchive::new(Cursor::new(&bytes)).expect("zip");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..zip.len() {
        let mut e = zip.by_index(i).expect("entry");
        let name = e.name().to_string();
        let mut d = vec![];
        e.read_to_end(&mut d).expect("read");
        if name.starts_with("ppt/charts/chart") && name.ends_with(".xml") && !name.contains("_rels") {
            d = xml.as_bytes().to_vec();
        }
        out.start_file(name, zip::write::SimpleFileOptions::default()).expect("start");
        std::io::Write::write_all(&mut out, &d).expect("write");
    }
    let p = deckcraft_pptx::import(&out.finish().expect("finish").into_inner()).expect("import");
    assert_eq!(chart_of(&p).cat_label_offset, Some(1000));
}
