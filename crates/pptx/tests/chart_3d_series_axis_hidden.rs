//! A 3-D chart's series axis (`c:serAx`, ECMA-376 Part 1 §21.2.2.175) whose labels are hidden
//! (`c:tickLblPos val="none"`, §21.2.2.207) keeps them hidden through a save: the flag is written as
//! `tickLblPos none` and read back. A visible series axis stays `nextTo`.

use std::io::{Cursor, Read};
use std::sync::Arc;

use deckcraft_geom::Xfrm;
use deckcraft_model::chart::{Chart, ChartType, View3d};
use deckcraft_model::{LayoutType, Presentation, Shape, ShapeId, ShapeKind, defaults};

fn deck(chart: Chart) -> Presentation {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let mut slide = defaults::new_slide(&mut p, layout).expect("slide");
    let id = ShapeId(p.alloc_id().expect("id"));
    slide.shapes.push(Shape {
        id,
        name: "Chart".into(),
        xfrm: Some(Xfrm::new(40.0, 40.0, 480.0, 320.0)),
        kind: ShapeKind::Chart(Box::new(chart)),
        ..Default::default()
    });
    p.slides.push(Arc::new(slide));
    p
}

fn chart_of(p: &Presentation) -> Chart {
    p.slides[0].shapes.iter().find_map(|s| if let ShapeKind::Chart(c) = &s.kind { Some(c.as_ref().clone()) } else { None }).expect("chart")
}

fn ser_ax(bytes: &[u8]) -> String {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let name = zip.file_names().find(|n| n.starts_with("ppt/charts/chart") && n.ends_with(".xml")).expect("chart part").to_string();
    let mut xml = String::new();
    zip.by_name(&name).expect("entry").read_to_string(&mut xml).expect("read");
    let a = xml.find("<c:serAx>").expect("series axis");
    let b = xml[a..].find("</c:serAx>").expect("closed") + a;
    xml[a..b].to_string()
}

fn chart(kind: ChartType, hidden: bool) -> Chart {
    let mut c = Chart::sample(kind);
    c.view3d = Some(View3d { series_rows: true, ..Default::default() });
    c.series_axis_hidden = hidden;
    c
}

/// Exports, imports, drops the kept raw part (so the part is rebuilt from the model) and exports
/// again; returns both series axes and the chart read back from the second save.
fn round_trip(c: Chart) -> (String, String, Chart) {
    let bytes = deckcraft_pptx::export(&deck(c)).expect("export");
    let first = ser_ax(&bytes);
    let mut edited = chart_of(&deckcraft_pptx::import(&bytes).expect("import"));
    edited.raw = None;
    let again = deckcraft_pptx::export(&deck(edited)).expect("export");
    let back = chart_of(&deckcraft_pptx::import(&again).expect("import"));
    (first, ser_ax(&again), back)
}

#[test]
fn hidden_series_axis_labels_are_saved_as_tick_label_position_none_and_read_back() {
    for kind in [ChartType::Area, ChartType::Column] {
        let (first, again, back) = round_trip(chart(kind, true));
        for xml in [&first, &again] {
            assert!(xml.contains(r#"<c:tickLblPos val="none"/>"#), "{kind:?}: {xml}");
            assert!(!xml.contains(r#"<c:tickLblPos val="nextTo"/>"#), "{kind:?}: {xml}");
        }
        assert!(back.series_axis_hidden, "{kind:?}: hidden series axis read back");
    }
}

#[test]
fn a_visible_series_axis_stays_next_to() {
    for kind in [ChartType::Area, ChartType::Column] {
        let (first, again, back) = round_trip(chart(kind, false));
        for xml in [&first, &again] {
            assert!(xml.contains(r#"<c:tickLblPos val="nextTo"/>"#), "{kind:?}: {xml}");
        }
        assert!(!back.series_axis_hidden, "{kind:?}");
    }
}
