#[test]
fn probe_radar_kind() {
    let xml = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart"><c:chart><c:autoTitleDeleted val="1"/><c:plotArea><c:layout/><c:radarChart><c:radarStyle val="marker"/><c:varyColors val="0"/><c:ser><c:idx val="0"/><c:order val="0"/><c:tx><c:v>S</c:v></c:tx><c:cat><c:strLit><c:ptCount val="3"/><c:pt idx="0"><c:v>A</c:v></c:pt></c:strLit></c:cat><c:val><c:numLit><c:ptCount val="3"/><c:pt idx="0"><c:v>3</c:v></c:pt></c:numLit></c:val></c:ser><c:axId val="1001"/><c:axId val="1002"/></c:radarChart></c:plotArea><c:plotVisOnly val="1"/></c:chart></c:chartSpace>"#;
    let p = probe_deck(xml);
    println!("marker style reads as {:?}", chart_kind(&p));
    let std = xml.replace("radarStyle val=\"marker\"", "radarStyle val=\"standard\"");
    assert!(std != xml, "replaced");
    println!("standard style reads as {:?}", chart_kind(&probe_deck(&std)));
}

fn probe_deck(xml: &str) -> deckcraft_model::Presentation {
    use deckcraft_geom::Xfrm;
    use deckcraft_model::chart::{Chart, ChartType};
    use deckcraft_model::{LayoutType, Shape, ShapeId, ShapeKind, defaults};
    use std::io::{Cursor, Read, Write};
    use std::sync::Arc;
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let mut slide = defaults::new_slide(&mut p, layout).expect("slide");
    let mut shape =
        Shape { id: ShapeId(p.alloc_id().expect("id")), name: "Chart".into(), xfrm: Some(Xfrm::new(40.0, 40.0, 480.0, 320.0)), ..Default::default() };
    let mut chart = Chart::sample(ChartType::Column);
    chart.title = None;
    shape.kind = ShapeKind::Chart(Box::new(chart));
    slide.shapes.push(shape);
    p.slides.push(Arc::new(slide));
    let bytes = deckcraft_pptx::export(&p).expect("export");
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default();
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).expect("entry");
        let name = entry.name().to_string();
        let mut data = vec![];
        entry.read_to_end(&mut data).expect("read");
        if name.starts_with("ppt/charts/chart") && name.ends_with(".xml") && !name.contains("_rels") {
            data = xml.as_bytes().to_vec();
        }
        out.start_file(&name, opts).expect("start");
        out.write_all(&data).expect("write");
    }
    deckcraft_pptx::import(&out.finish().expect("finish").into_inner()).expect("import")
}

fn chart_kind(p: &deckcraft_model::Presentation) -> Option<deckcraft_model::chart::ChartType> {
    p.slides.iter().flat_map(|s| s.shapes.iter()).find_map(|s| match &s.kind {
        deckcraft_model::ShapeKind::Chart(c) => Some(c.kind),
        _ => None,
    })
}

#[test]
fn probe_written_style() {
    use deckcraft_geom::Xfrm;
    use deckcraft_model::{LayoutType, Shape, ShapeId, ShapeKind, defaults};
    use std::io::Read;
    use std::sync::Arc;
    for k in
        [deckcraft_model::chart::ChartType::Radar, deckcraft_model::chart::ChartType::RadarMarkers, deckcraft_model::chart::ChartType::FilledRadar]
    {
        let mut p = defaults::new_presentation(None);
        p.slides.clear();
        let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
        let mut slide = defaults::new_slide(&mut p, layout).expect("slide");
        let mut chart = deckcraft_model::chart::Chart::sample(k);
        chart.title = None;
        let mut shape = Shape {
            id: ShapeId(p.alloc_id().expect("id")),
            name: "Chart".into(),
            xfrm: Some(Xfrm::new(40.0, 40.0, 480.0, 320.0)),
            ..Default::default()
        };
        shape.kind = ShapeKind::Chart(Box::new(chart));
        slide.shapes.push(shape);
        p.slides.push(Arc::new(slide));
        let bytes = deckcraft_pptx::export(&p).expect("export");
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).expect("zip");
        for i in 0..zip.len() {
            let mut e = zip.by_index(i).expect("e");
            if e.name().starts_with("ppt/charts/chart") && e.name().ends_with(".xml") && !e.name().contains("_rels") {
                let mut b = vec![];
                e.read_to_end(&mut b).expect("read");
                let s = String::from_utf8_lossy(&b).into_owned();
                let got = s.split("radarStyle val=\"").nth(1).map(|r| r.split('"').next().unwrap_or_default().to_string());
                println!("{k:?} writes {got:?}");
                break;
            }
        }
    }
}
