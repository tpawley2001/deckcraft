//! A 3-D pie (`c:pie3DChart`, ECMA-376 Part 1 §21.2.2.141) is read with its `c:view3D`
//! (§21.2.2.228) and written back as a `c:pie3DChart` with that view once the chart is edited; a
//! 2-D pie stays a `c:pieChart` without a view.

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

fn pie(view: Option<View3d>) -> Chart {
    let mut c = Chart::sample(ChartType::Pie);
    c.view3d = view;
    c
}

#[test]
fn a_3d_pie_is_saved_as_pie3d_chart_with_its_view() {
    let view = View3d { rot_x: 30.0, rot_y: 45.0, perspective: 30.0, right_angle_axes: false, ..Default::default() };
    let bytes = deckcraft_pptx::export(&deck(pie(Some(view.clone())))).expect("export");
    let xml = chart_part(&bytes);
    for part in
        ["<c:pie3DChart>", "<c:view3D>", r#"<c:rotX val="30"/>"#, r#"<c:rotY val="45"/>"#, r#"<c:perspective val="30"/>"#, r#"<c:rAngAx val="0"/>"#]
    {
        assert!(xml.contains(part), "{part} in {xml}");
    }
    assert!(!xml.contains("<c:pieChart>") && !xml.contains("serAx") && !xml.contains("bar3DChart"), "{xml}");
    let back = chart_of(&deckcraft_pptx::import(&bytes).expect("import"));
    assert_eq!(back.kind, ChartType::Pie);
    let v = back.view3d.expect("the view is read back");
    assert_eq!((v.rot_x, v.rot_y, v.perspective, v.right_angle_axes), (30.0, 45.0, 30.0, false));

    // Edited after loading (so the part is rebuilt from the model, not written back verbatim).
    let mut edited = chart_of(&deckcraft_pptx::import(&bytes).expect("import"));
    edited.raw = None;
    edited.categories[0] = "Edited".into();
    let again = deckcraft_pptx::export(&deck(edited)).expect("export");
    assert!(chart_part(&again).contains("<c:pie3DChart>"));
    let v = chart_of(&deckcraft_pptx::import(&again).expect("import")).view3d.expect("view kept");
    assert_eq!((v.rot_x, v.rot_y), (30.0, 45.0));
}

#[test]
fn a_flat_pie_stays_a_pie_chart() {
    let bytes = deckcraft_pptx::export(&deck(pie(None))).expect("export");
    let xml = chart_part(&bytes);
    assert!(xml.contains("<c:pieChart>") && !xml.contains("pie3DChart") && !xml.contains("view3D"), "{xml}");
    assert_eq!(chart_of(&deckcraft_pptx::import(&bytes).expect("import")).view3d, None);
}
