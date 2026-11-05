//! Scratch probe (to delete).

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_engine::render::{RenderOpts, render_slide};
use deckcraft_geom::Xfrm;
use deckcraft_model::chart::{Chart, ChartType};
use deckcraft_model::{LayoutType, Presentation, Shape, ShapeId, ShapeKind, defaults};

const SCALE: f64 = 4.0;

fn radar_xml(style: &str, marker: &str) -> String {
    let vals = [40, 10, 12, 10, 12];
    let pts: String = vals.iter().enumerate().map(|(i, v)| format!(r#"<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>"#)).collect();
    let cats: String = (0..vals.len()).map(|i| format!(r#"<c:pt idx="{i}"><c:v>C{i}</c:v></c:pt>"#)).collect();
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><c:chart><c:autoTitleDeleted val="1"/><c:plotArea><c:layout/><c:radarChart><c:radarStyle val="{style}"/><c:varyColors val="0"/><c:ser><c:idx val="0"/><c:order val="0"/><c:tx><c:v>S</c:v></c:tx>{marker}<c:cat><c:strLit><c:ptCount val="5"/>{cats}</c:strLit></c:cat><c:val><c:numLit><c:formatCode>General</c:formatCode><c:ptCount val="5"/>{pts}</c:numLit></c:val></c:ser><c:axId val="1001"/><c:axId val="1002"/></c:radarChart><c:catAx><c:axId val="1001"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="b"/><c:majorGridlines/><c:tickLblPos val="nextTo"/><c:crossAx val="1002"/><c:crosses val="autoZero"/><c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/></c:catAx><c:valAx><c:axId val="1002"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="l"/><c:majorGridlines/><c:numFmt formatCode="General" sourceLinked="1"/><c:tickLblPos val="nextTo"/><c:crossAx val="1001"/><c:crosses val="autoZero"/><c:crossBetween val="between"/></c:valAx></c:plotArea><c:plotVisOnly val="1"/></c:chart></c:chartSpace>"#
    )
}

fn chart_deck() -> Presentation {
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
    p
}

fn with_chart_part(xml: &str) -> Presentation {
    let bytes = deckcraft_pptx::export(&chart_deck()).expect("export");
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

fn chart_of(p: &Presentation) -> &Chart {
    p.slides
        .iter()
        .flat_map(|s| s.shapes.iter())
        .find_map(|s| match &s.kind {
            ShapeKind::Chart(c) => Some(c.as_ref()),
            _ => None,
        })
        .expect("chart")
}

#[test]
fn probe_rows() {
    for (name, xml) in [
        ("standard", radar_xml("standard", "")),
        ("marker", radar_xml("marker", "")),
        ("none", radar_xml("marker", r#"<c:marker><c:symbol val="none"/></c:marker>"#)),
    ] {
        let p = with_chart_part(&xml);
        let c = chart_of(&p);
        println!(
            "{name}: kind {:?} text_size {:?} cat_text {:?} val_text {:?} legend {:?} gridlines {} implicit {}",
            c.kind, c.text_size, c.cat_label_text, c.val_label_text, c.legend, c.gridlines, c.implicit_format
        );
        let img = render_slide(&p, 0, &RenderOpts { scale: SCALE, ..Default::default() });
        let mut rows: Vec<f64> = vec![];
        for y in 0..img.height {
            let mut hit = false;
            for x in 0..img.width {
                let [r, g, b, _] = img.pixel(x, y);
                if i32::from(b) > i32::from(r) + 60 && i32::from(b) > i32::from(g) + 25 {
                    hit = true;
                    break;
                }
            }
            if hit {
                rows.push(f64::from(y) / SCALE);
            }
        }
        let first = rows.first().copied().unwrap_or(-1.0);
        let last = rows.last().copied().unwrap_or(-1.0);
        let count = rows.len();
        println!("{name}: first blue row {first:.2} last {last:.2} rows {count}");
        // gaps in the row list
        let mut gaps = vec![];
        for w in rows.windows(2) {
            if w[1] - w[0] > 1.5 {
                gaps.push((w[0], w[1]));
            }
        }
        println!("{name}: gaps {gaps:?}");
    }
}
