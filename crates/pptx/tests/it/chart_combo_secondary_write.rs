//! A combo chart rebuilt from the model keeps its secondary value axis: the series plotted on it,
//! the axis' bounds, major unit, number format, direction and visibility (ECMA-376 Part 1
//! §21.2.2.226 `c:valAx`, §21.2.2.9 `c:axId`, §21.2.2.33 `c:crosses`).

use std::io::{Cursor, Read};
use std::sync::Arc;

use deckcraft_geom::Xfrm;
use deckcraft_model::chart::{Chart, ChartType};
use deckcraft_model::{LayoutType, Shape, ShapeId, ShapeKind, defaults};

fn deck(chart: Chart) -> Vec<u8> {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let mut slide = defaults::new_slide(&mut p, layout).expect("slide");
    let mut shape =
        Shape { id: ShapeId(p.alloc_id().expect("id")), name: "Combo".into(), xfrm: Some(Xfrm::new(40.0, 40.0, 480.0, 300.0)), ..Default::default() };
    shape.kind = ShapeKind::Chart(Box::new(chart));
    slide.shapes.push(shape);
    p.slides.push(Arc::new(slide));
    deckcraft_pptx::export(&p).expect("export")
}

fn chart_of(bytes: &[u8]) -> Chart {
    let p = deckcraft_pptx::import(bytes).expect("import");
    p.slides
        .iter()
        .flat_map(|s| s.shapes.iter())
        .find_map(|s| match &s.kind {
            ShapeKind::Chart(c) if s.name == "Combo" => Some((**c).clone()),
            _ => None,
        })
        .expect("combo chart")
}

fn chart_part(bytes: &[u8]) -> String {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let name = (0..zip.len())
        .map(|i| zip.by_index(i).expect("entry").name().to_string())
        .find(|n| n.starts_with("ppt/charts/chart") && n.ends_with(".xml"))
        .expect("chart part");
    let mut s = String::new();
    zip.by_name(&name).expect("chart").read_to_string(&mut s).expect("read");
    s
}

fn combo_with_secondary() -> Chart {
    let mut c = Chart::sample(ChartType::Combo);
    let last = c.series.len() - 1;
    c.series[last].secondary_axis = true;
    c.y2_min = Some(10.0);
    c.y2_max = Some(90.0);
    c.y2_major = Some(20.0);
    c.y2_format = Some("0.0%".into());
    c.y2_reversed = true;
    c
}

#[test]
fn secondary_axis_series_and_settings_survive_a_rebuild() {
    let src = combo_with_secondary();
    let back = chart_of(&deck(src.clone()));
    assert_eq!(back.kind, ChartType::Combo);
    let flags: Vec<bool> = back.series.iter().map(|s| s.secondary_axis).collect();
    let want: Vec<bool> = src.series.iter().map(|s| s.secondary_axis).collect();
    assert_eq!(flags, want, "which series sit on the secondary axis");
    assert_eq!((back.y2_min, back.y2_max, back.y2_major), (Some(10.0), Some(90.0), Some(20.0)));
    assert_eq!(back.y2_format.as_deref(), Some("0.0%"));
    assert!(back.y2_reversed && !back.y2_hidden);
    // The primary axis is untouched by the secondary one.
    assert_eq!((back.y_min, back.y_max, back.y_format.clone()), (src.y_min, src.y_max, src.y_format.clone()));
}

#[test]
fn a_hidden_secondary_axis_stays_hidden() {
    let mut src = combo_with_secondary();
    src.y2_hidden = true;
    let back = chart_of(&deck(src));
    assert!(back.series.last().is_some_and(|s| s.secondary_axis));
    assert!(back.y2_hidden);
}

#[test]
fn secondary_axes_are_written_as_their_own_pair() {
    let xml = chart_part(&deck(combo_with_secondary()));
    // Two value axes and two category axes: the secondary pair (its category axis deleted).
    assert_eq!(xml.matches("<c:valAx>").count(), 2, "{xml}");
    assert_eq!(xml.matches("<c:catAx>").count(), 2, "{xml}");
    assert!(xml.contains(r#"<c:axPos val="r"/>"#), "secondary value axis on the right: {xml}");
    assert!(xml.contains(r#"<c:crosses val="max"/>"#), "secondary value axis crosses at max: {xml}");
}

#[test]
fn a_combo_without_secondary_series_keeps_one_axis_pair() {
    let xml = chart_part(&deck(Chart::sample(ChartType::Combo)));
    assert_eq!(xml.matches("<c:valAx>").count(), 1, "{xml}");
    assert_eq!(xml.matches("<c:catAx>").count(), 1, "{xml}");
}
