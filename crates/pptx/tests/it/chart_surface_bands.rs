//! A surface chart's band formats (`c:bandFmts`, ECMA-376 Part 1 §21.2.2.14) and wireframe flag
//! (`c:wireframe`, §21.2.2.227) are written in schema order and read back after a rebuild.

use std::io::{Cursor, Read};
use std::sync::Arc;

use deckcraft_color::Rgba;
use deckcraft_geom::Xfrm;
use deckcraft_model::chart::{BandFormat, Chart, ChartType, SurfaceStyle};
use deckcraft_model::style::{ColorRef, Fill};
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

fn chart_part(bytes: &[u8]) -> String {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let name = zip.file_names().find(|n| n.starts_with("ppt/charts/chart") && n.ends_with(".xml")).expect("chart part").to_string();
    let mut xml = String::new();
    zip.by_name(&name).expect("entry").read_to_string(&mut xml).expect("read");
    xml
}

fn chart_of(p: &Presentation) -> Chart {
    p.slides[0].shapes.iter().find_map(|s| if let ShapeKind::Chart(c) = &s.kind { Some(c.as_ref().clone()) } else { None }).expect("chart")
}

fn styled(wireframe: bool) -> Chart {
    let mut c = Chart::sample(ChartType::Surface);
    let red = Fill::solid(ColorRef::rgb(Rgba::rgb(255, 0, 0)));
    c.surface = Some(SurfaceStyle {
        wireframe,
        // Band 0 has no formatting of its own and is left out of the list.
        bands: vec![BandFormat { idx: 2, fill: Some(red), line: None }, BandFormat { idx: 0, fill: None, line: None }],
    });
    c
}

#[test]
fn band_formats_and_wireframe_survive_a_rebuild() {
    for wireframe in [false, true] {
        let bytes = deckcraft_pptx::export(&deck(styled(wireframe))).expect("export");
        let mut back = chart_of(&deckcraft_pptx::import(&bytes).expect("import"));
        back.raw = None;
        let again = deckcraft_pptx::export(&deck(back)).expect("export");
        let xml = chart_part(&again);
        let g = &xml[xml.find("<c:surfaceChart>").expect("surface group")..xml.find("</c:surfaceChart>").expect("end")];
        // CT_SurfaceChart: wireframe, the series, bandFmts, then the axis ids.
        let (w, s, b, a) = (g.find("<c:wireframe"), g.find("<c:ser>"), g.find("<c:bandFmts>"), g.find("<c:axId"));
        assert!(w < s && s < b && b < a && w.is_some(), "schema order: {g}");
        assert_eq!(g.matches("<c:bandFmt>").count(), 1, "only the formatted band: {g}");
        let style = chart_of(&deckcraft_pptx::import(&again).expect("import")).surface.expect("surface style");
        assert_eq!(style.wireframe, wireframe);
        assert_eq!(style.bands.len(), 1);
        assert_eq!(style.bands[0].idx, 2);
        assert!(matches!(style.bands[0].fill, Some(Fill::Solid { .. })), "{:?}", style.bands[0]);
    }
}
