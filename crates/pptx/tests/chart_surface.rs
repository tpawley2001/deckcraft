//! A surface chart (ECMA-376 Part 1 §21.2.2.204 `c:surfaceChart`, §21.2.2.203 `c:surface3DChart`) rebuilt from
//! the model is saved as a surface chart, with its category, value and series axes (issue #2420), not as an
//! area chart.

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

fn chart_part(bytes: &[u8]) -> String {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let name = zip.file_names().find(|n| n.starts_with("ppt/charts/chart") && n.ends_with(".xml")).expect("chart part").to_string();
    let mut xml = String::new();
    zip.by_name(&name).expect("entry").read_to_string(&mut xml).expect("read");
    xml
}

/// Exports, imports, edits (so the part is rebuilt from the model) and exports again.
fn round_trip(c: Chart) -> (String, String, Chart) {
    let bytes = deckcraft_pptx::export(&deck(c)).expect("export");
    let first = chart_part(&bytes);
    let mut edited = chart_of(&deckcraft_pptx::import(&bytes).expect("import"));
    edited.raw = None;
    edited.categories[0] = "Edited".into();
    let again = deckcraft_pptx::export(&deck(edited)).expect("export");
    let back = chart_of(&deckcraft_pptx::import(&again).expect("import"));
    (first, chart_part(&again), back)
}

fn group<'a>(xml: &'a str, tag: &str) -> &'a str {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let a = xml.find(&open).unwrap_or_else(|| panic!("{open} in {xml}"));
    let b = xml.find(&close).unwrap_or_else(|| panic!("{close} in {xml}"));
    &xml[a..b]
}

#[test]
fn a_contour_chart_is_saved_as_surface_chart_with_three_axes() {
    let mut c = Chart::sample(ChartType::Surface);
    c.view3d = None;
    let (first, again, back) = round_trip(c);
    for xml in [&first, &again] {
        assert!(!xml.contains("<c:areaChart>") && !xml.contains("<c:area3DChart>") && !xml.contains("<c:lineChart>"), "{xml}");
        let g = group(xml, "c:surfaceChart");
        assert_eq!(g.matches("<c:ser>").count(), 3, "{g}");
        assert_eq!(g.matches("<c:axId ").count(), 3, "category, value and series axes: {g}");
        assert!(xml.contains("<c:serAx>") && xml.contains("<c:catAx>") && xml.contains("<c:valAx>"), "{xml}");
        assert!(!xml.contains("<c:surface3DChart>"), "{xml}");
    }
    assert_eq!(back.kind, ChartType::Surface);
    assert_eq!(back.series.len(), 3);
    assert_eq!(back.categories[0], "Edited");
}

#[test]
fn a_3d_surface_chart_is_saved_as_surface3d_chart_with_its_view() {
    let mut c = Chart::sample(ChartType::Surface);
    c.view3d = Some(View3d { rot_x: 15.0, rot_y: 20.0, perspective: 30.0, ..Default::default() });
    let (first, again, back) = round_trip(c);
    for xml in [&first, &again] {
        assert!(!xml.contains("<c:areaChart>") && !xml.contains("<c:area3DChart>"), "{xml}");
        let g = group(xml, "c:surface3DChart");
        assert_eq!(g.matches("<c:axId ").count(), 3, "{g}");
        for part in ["<c:view3D>", r#"<c:rotX val="15"/>"#, r#"<c:rotY val="20"/>"#, "<c:serAx>"] {
            assert!(xml.contains(part), "{part} in {xml}");
        }
    }
    assert_eq!(back.kind, ChartType::Surface);
    assert!(back.view3d.is_some_and(|v| v.rot_x == 15.0 && v.rot_y == 20.0));
}
