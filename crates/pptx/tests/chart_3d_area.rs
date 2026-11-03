//! A 3-D area chart (`c:area3DChart`, ECMA-376 Part 1 §21.2.2.4) is read with its `c:view3D`
//! (§21.2.2.228) and written back as a `c:area3DChart` with that view; standard grouping puts each
//! series in its own depth row and so carries a series axis (`c:serAx`). A 2-D area chart stays a
//! `c:areaChart` without a view.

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

fn area(kind: ChartType, view: Option<View3d>) -> Chart {
    let mut c = Chart::sample(kind);
    c.view3d = view;
    c
}

/// Exports, imports, edits (so the part is rebuilt from the model, not written back verbatim) and
/// exports again; returns both chart parts and the chart read back from the second.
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

#[test]
fn a_standard_3d_area_is_saved_as_area3d_chart_with_its_view_and_a_series_axis() {
    let view = View3d { rot_x: 15.0, rot_y: 20.0, perspective: 30.0, right_angle_axes: false, series_rows: true, ..Default::default() };
    let (first, again, back) = round_trip(area(ChartType::Area, Some(view)));
    for xml in [&first, &again] {
        for part in [
            "<c:area3DChart>",
            "<c:view3D>",
            r#"<c:rotX val="15"/>"#,
            r#"<c:rotY val="20"/>"#,
            r#"<c:perspective val="30"/>"#,
            r#"<c:rAngAx val="0"/>"#,
            r#"<c:grouping val="standard"/>"#,
            "<c:serAx>",
        ] {
            assert!(xml.contains(part), "{part} in {xml}");
        }
        assert!(!xml.contains("<c:areaChart>") && !xml.contains("bar3DChart"), "{xml}");
        let group = &xml[xml.find("<c:area3DChart>").unwrap()..xml.find("</c:area3DChart>").expect("closed")];
        assert_eq!(group.matches("<c:axId ").count(), 3, "standard grouping has category, value and series axes: {group}");
    }
    assert_eq!(back.kind, ChartType::Area);
    let v = back.view3d.expect("the view is read back");
    assert_eq!((v.rot_x, v.rot_y, v.perspective, v.right_angle_axes, v.series_rows), (15.0, 20.0, 30.0, false, true));
}

#[test]
fn a_stacked_3d_area_keeps_its_grouping_and_has_no_series_axis() {
    for (kind, grouping) in [(ChartType::StackedArea, "stacked"), (ChartType::PercentArea, "percentStacked")] {
        let view = View3d { rot_x: 30.0, rot_y: 40.0, series_rows: false, ..Default::default() };
        let (_, again, back) = round_trip(area(kind, Some(view)));
        assert!(again.contains("<c:area3DChart>") && again.contains(&format!(r#"<c:grouping val="{grouping}"/>"#)), "{again}");
        assert!(!again.contains("serAx"), "{grouping}: no series axis: {again}");
        assert_eq!(back.kind, kind);
        let v = back.view3d.expect("view kept");
        assert_eq!((v.rot_x, v.rot_y, v.series_rows), (30.0, 40.0, false));
    }
}

#[test]
fn an_area3d_chart_part_is_read_with_its_view() {
    // The shape PowerPoint writes (python-pptx's chart-type deck): no gapDepth, a serAx.
    let mut c = area(ChartType::Area, Some(View3d { series_rows: true, ..Default::default() }));
    c.view3d.as_mut().unwrap().rot_x = 25.0;
    let bytes = deckcraft_pptx::export(&deck(c)).expect("export");
    let back = chart_of(&deckcraft_pptx::import(&bytes).expect("import"));
    let v = back.view3d.expect("an area3DChart has a view");
    assert_eq!((v.rot_x, v.rot_y, v.series_rows), (25.0, 20.0, true));
}

#[test]
fn a_flat_area_stays_an_area_chart() {
    for kind in [ChartType::Area, ChartType::StackedArea, ChartType::PercentArea] {
        let (_, again, back) = round_trip(area(kind, None));
        assert!(
            again.contains("<c:areaChart>") && !again.contains("area3DChart") && !again.contains("view3D") && !again.contains("serAx"),
            "{again}"
        );
        assert_eq!(back.view3d, None);
    }
}
