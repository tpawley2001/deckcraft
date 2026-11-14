//! A flat pie chart in chart style 18 (`c:style val="18"`) with an automatic layout (empty
//! `c:layout`, ECMA-376 Part 1 §21.2.2.95), an automatic title (no `c:tx`, so the series name),
//! a right legend (`c:legendPos val="r"`, §21.2.2.94), three categories and 18 pt chart text,
//! in a 480 x 320 pt frame at (120, 110), Calibri theme fonts. Expected values were measured
//! from PowerPoint's PDF export of such a chart (72 dpi raster, slide points): the pie's coloured
//! pixels span x 184..446 and y 156..418, the legend keys x 519..528. The same chart in style 2
//! with four categories already matches (`crates/render/src/tests_chart_pie_auto_layout.rs`).

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_engine::render::{RenderOpts, render_slide};
use deckcraft_geom::Xfrm;
use deckcraft_model::chart::{Chart, ChartType};
use deckcraft_model::{LayoutType, Presentation, Shape, ShapeId, ShapeKind, defaults};

const SCALE: f64 = 2.0;

fn chart_deck() -> Presentation {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let mut slide = defaults::new_slide(&mut p, layout).expect("slide");
    let mut shape = Shape {
        id: ShapeId(p.alloc_id().expect("id")),
        name: "Chart".into(),
        xfrm: Some(Xfrm::new(120.0, 110.0, 480.0, 320.0)),
        ..Default::default()
    };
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
    let mut replaced = false;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).expect("entry");
        let name = entry.name().to_string();
        let mut data = vec![];
        entry.read_to_end(&mut data).expect("read");
        if name.starts_with("ppt/charts/chart") && name.ends_with(".xml") && !name.contains("_rels") {
            data = xml.as_bytes().to_vec();
            replaced = true;
        }
        out.start_file(&name, opts).expect("start");
        out.write_all(&data).expect("write");
    }
    assert!(replaced, "the exported deck has a chart part");
    let mut p = deckcraft_pptx::import(&out.finish().expect("finish").into_inner()).expect("import");
    // PowerPoint's reference is set in Calibri (the Office theme's fonts).
    for m in &mut p.masters {
        let fonts = &mut Arc::make_mut(m).theme.fonts;
        fonts.minor.latin = "Calibri".into();
        fonts.major.latin = "Calibri".into();
    }
    p
}

/// `style`: the chart style; `cats`: (name, value) per slice.
fn pie_xml(style: u32, cats: &[(&str, &str)]) -> String {
    let n = cats.len();
    let names: String = cats.iter().enumerate().map(|(i, c)| format!(r#"<c:pt idx="{i}"><c:v>{}</c:v></c:pt>"#, c.0)).collect();
    let vals: String = cats.iter().enumerate().map(|(i, c)| format!(r#"<c:pt idx="{i}"><c:v>{}</c:v></c:pt>"#, c.1)).collect();
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><c:roundedCorners val="0"/><c:style val="{style}"/><c:chart><c:title><c:layout/><c:overlay val="0"/></c:title><c:autoTitleDeleted val="0"/><c:plotArea><c:layout/><c:pieChart><c:varyColors val="1"/><c:ser><c:idx val="0"/><c:order val="0"/><c:tx><c:v>Sales</c:v></c:tx><c:cat><c:strLit><c:ptCount val="{n}"/>{names}</c:strLit></c:cat><c:val><c:numLit><c:formatCode>General</c:formatCode><c:ptCount val="{n}"/>{vals}</c:numLit></c:val></c:ser><c:firstSliceAng val="0"/></c:pieChart></c:plotArea><c:legend><c:legendPos val="r"/><c:layout/><c:overlay val="0"/></c:legend><c:plotVisOnly val="1"/></c:chart><c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz="1800"/></a:pPr><a:endParaRPr lang="en-US"/></a:p></c:txPr></c:chartSpace>"#
    )
}

/// Clearly coloured (a slice or a legend key), not text grey, black or white.
fn coloured(px: &[u8]) -> bool {
    let (r, g, b) = (i32::from(px[0]), i32::from(px[1]), i32::from(px[2]));
    (r - g).abs() + (g - b).abs() > 40
}

/// Bounding box (slide points) of coloured pixels with x in [x0, x1) slide points.
fn bbox(p: &Presentation, x0: f64, x1: f64) -> (f64, f64, f64, f64) {
    let img = render_slide(p, 0, &RenderOpts { scale: SCALE, ..Default::default() });
    let (mut minx, mut maxx, mut miny, mut maxy) = (u32::MAX, 0, u32::MAX, 0);
    for y in (110.0 * SCALE) as u32..(430.0 * SCALE) as u32 {
        for x in (x0 * SCALE) as u32..(x1 * SCALE) as u32 {
            if coloured(img.pixel(x, y).as_slice()) {
                minx = minx.min(x);
                maxx = maxx.max(x);
                miny = miny.min(y);
                maxy = maxy.max(y);
            }
        }
    }
    assert!(minx <= maxx, "nothing coloured in x {x0}..{x1}");
    (f64::from(minx) / SCALE, f64::from(maxx) / SCALE, f64::from(miny) / SCALE, f64::from(maxy) / SCALE)
}

const THREE: [(&str, &str); 3] = [("1st Qtr", "8.2"), ("2nd Qtr", "3.2"), ("3rd Qtr", "1.4")];

#[test]
fn style_18_pie_sits_where_powerpoint_puts_it() {
    let p = with_chart_part(&pie_xml(18, &THREE));
    let (x0, x1, y0, y1) = bbox(&p, 120.0, 490.0);
    assert!((x0 - 184.0).abs() <= 2.5 && (x1 - 446.0).abs() <= 2.5, "pie x {x0:.1}..{x1:.1} (PowerPoint 184..446)");
    assert!((y0 - 156.0).abs() <= 2.5 && (y1 - 418.0).abs() <= 2.5, "pie y {y0:.1}..{y1:.1} (PowerPoint 156..418)");
}

#[test]
fn style_18_legend_keys_sit_where_powerpoint_puts_them() {
    let p = with_chart_part(&pie_xml(18, &THREE));
    let (k0, k1, _, _) = bbox(&p, 490.0, 600.0);
    assert!((k0 - 519.0).abs() <= 2.0, "first legend key left {k0:.1} (PowerPoint 519)");
    assert!((k1 - 528.0).abs() <= 2.0, "legend key right {k1:.1} (PowerPoint 528)");
}
