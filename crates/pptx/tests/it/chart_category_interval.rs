//! A category axis' label and tick-mark interval (`c:tickLblSkip`, `c:tickMarkSkip`, ECMA-376 Part 1
//! §21.2.2.208/209): read, kept in the model and written back right after `c:lblOffset`.

use std::io::{Cursor, Read};

use deckcraft_geom::Xfrm;
use deckcraft_model::chart::{Chart, ChartType};
use deckcraft_model::{Presentation, Shape, ShapeKind, defaults};

fn deck(c: Chart) -> Presentation {
    let mut p = defaults::new_presentation(None);
    let layout = defaults::layout_of_kind(&p, deckcraft_model::LayoutType::Blank).unwrap_or_default();
    let mut s = defaults::new_slide(&mut p, layout).expect("slide");
    s.shapes.push(Shape { xfrm: Some(Xfrm::new(40.0, 40.0, 480.0, 300.0)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() });
    p.slides = vec![std::sync::Arc::new(s)];
    p
}

fn chart_xml(bytes: &[u8]) -> String {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let name = (0..z.len())
        .map(|i| z.by_index(i).expect("entry").name().to_string())
        .find(|n| n.starts_with("ppt/charts/chart") && n.ends_with(".xml"))
        .expect("chart part");
    let mut xml = String::new();
    z.by_name(&name).expect("chart").read_to_string(&mut xml).expect("read");
    xml
}

fn first_chart(p: &Presentation) -> Chart {
    for s in &p.slides {
        for sh in &s.shapes {
            if let ShapeKind::Chart(c) = &sh.kind {
                return (**c).clone();
            }
        }
    }
    panic!("no chart");
}

fn with_interval(kind: ChartType, lbl: Option<u32>, mark: Option<u32>) -> Chart {
    let mut c = Chart::sample(kind);
    c.cat_label_skip = lbl;
    c.cat_mark_skip = mark;
    c
}

#[test]
fn interval_is_written_after_lbl_offset_and_reads_back() {
    for kind in [ChartType::Column, ChartType::Line, ChartType::Area] {
        let bytes = deckcraft_pptx::export(&deck(with_interval(kind, Some(3), Some(2)))).expect("export");
        let xml = chart_xml(&bytes);
        let off = xml.find("<c:lblOffset").unwrap_or_else(|| panic!("{kind:?}: no lblOffset: {xml}"));
        let lbl = xml.find(r#"<c:tickLblSkip val="3"/>"#).unwrap_or_else(|| panic!("{kind:?}: no tickLblSkip: {xml}"));
        let mark = xml.find(r#"<c:tickMarkSkip val="2"/>"#).unwrap_or_else(|| panic!("{kind:?}: no tickMarkSkip: {xml}"));
        assert!(off < lbl && lbl < mark, "{kind:?}: CT_CatAx order lblOffset, tickLblSkip, tickMarkSkip: {xml}");
        if let Some(nm) = xml.find("<c:noMultiLvlLbl") {
            assert!(mark < nm, "{kind:?}: tickMarkSkip before noMultiLvlLbl: {xml}");
        }
        let back = first_chart(&deckcraft_pptx::import(&bytes).expect("import"));
        assert_eq!((back.cat_label_skip, back.cat_mark_skip), (Some(3), Some(2)), "{kind:?}");
    }
}

#[test]
fn only_label_interval_set() {
    let bytes = deckcraft_pptx::export(&deck(with_interval(ChartType::Column, Some(1), None))).expect("export");
    let xml = chart_xml(&bytes);
    assert!(xml.contains(r#"<c:tickLblSkip val="1"/>"#), "{xml}");
    assert!(!xml.contains("tickMarkSkip"), "{xml}");
    let back = first_chart(&deckcraft_pptx::import(&bytes).expect("import"));
    assert_eq!((back.cat_label_skip, back.cat_mark_skip), (Some(1), None));
}

#[test]
fn automatic_interval_writes_nothing() {
    let bytes = deckcraft_pptx::export(&deck(with_interval(ChartType::Column, None, None))).expect("export");
    let xml = chart_xml(&bytes);
    assert!(!xml.contains("tickLblSkip") && !xml.contains("tickMarkSkip"), "{xml}");
    let back = first_chart(&deckcraft_pptx::import(&bytes).expect("import"));
    assert_eq!((back.cat_label_skip, back.cat_mark_skip), (None, None));
}
