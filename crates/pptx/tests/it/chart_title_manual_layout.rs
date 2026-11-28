//! A chart title placed by hand (`c:title/c:layout/c:manualLayout`, ECMA-376 Part 1 §21.2.2.95, with
//! `c:xMode`/`c:yMode` "edge", §21.2.2.209/.211: `c:x`/`c:y` are the title's top-left corner as
//! fractions of the chart frame) is drawn there, not centred at the top. PowerPoint's PDF export puts
//! the text's left edge ~3 pt right of the x position (measured 2.9 pt at 18 pt and 3.1 pt at
//! 10.8 pt) and keeps the layout through saves of an edited chart.

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_engine::render::{Image, RenderOpts, render_slide};
use deckcraft_geom::Xfrm;
use deckcraft_model::chart::{Chart, ChartType};
use deckcraft_model::{Presentation, Shape, ShapeKind, defaults};

const SCALE: f64 = 2.0;
const X0: f64 = 40.0;
const Y0: f64 = 40.0;
const W: f64 = 480.0;
const H: f64 = 300.0;
const SIZE: f64 = 18.0;

/// A column chart (blue bars, both axes deleted, no legend) whose red 18 pt title is placed at
/// (`x`, `y`) in edge mode, or automatically when `None`.
fn chart_xml(at: Option<(f64, f64)>) -> String {
    let layout = match at {
        Some((x, y)) => format!(
            r#"<c:layout><c:manualLayout><c:xMode val="edge"/><c:yMode val="edge"/><c:x val="{x}"/><c:y val="{y}"/></c:manualLayout></c:layout>"#
        ),
        None => "<c:layout/>".to_string(),
    };
    format!(
        r#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><c:chart><c:title><c:tx><c:rich><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz="1800"><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill></a:defRPr></a:pPr><a:r><a:rPr lang="en-US" sz="1800"><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill></a:rPr><a:t>Title</a:t></a:r></a:p></c:rich></c:tx>{layout}<c:overlay val="0"/></c:title><c:autoTitleDeleted val="0"/><c:plotArea><c:layout/><c:barChart><c:barDir val="col"/><c:grouping val="clustered"/><c:varyColors val="0"/><c:ser><c:idx val="0"/><c:order val="0"/><c:tx><c:v>S</c:v></c:tx><c:spPr><a:solidFill><a:srgbClr val="4472C4"/></a:solidFill></c:spPr><c:cat><c:strLit><c:ptCount val="2"/><c:pt idx="0"><c:v>A</c:v></c:pt><c:pt idx="1"><c:v>B</c:v></c:pt></c:strLit></c:cat><c:val><c:numLit><c:ptCount val="2"/><c:pt idx="0"><c:v>1</c:v></c:pt><c:pt idx="1"><c:v>2</c:v></c:pt></c:numLit></c:val></c:ser><c:gapWidth val="150"/><c:axId val="1"/><c:axId val="2"/></c:barChart><c:catAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="1"/><c:axPos val="b"/><c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/><c:crossAx val="2"/><c:crosses val="autoZero"/><c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/><c:noMultiLvlLbl val="0"/></c:catAx><c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="1"/><c:axPos val="l"/><c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/><c:crossAx val="1"/><c:crosses val="autoZero"/><c:crossBetween val="between"/></c:valAx></c:plotArea><c:plotVisOnly val="1"/></c:chart></c:chartSpace>"#
    )
}

fn import(xml: &str) -> Presentation {
    let mut p = defaults::new_presentation(None);
    let layout = defaults::layout_of_kind(&p, deckcraft_model::LayoutType::Blank).unwrap_or_default();
    let mut s = defaults::new_slide(&mut p, layout).expect("slide");
    s.shapes.push(Shape {
        xfrm: Some(Xfrm::new(X0, Y0, W, H)),
        kind: ShapeKind::Chart(Box::new(Chart::sample(ChartType::Column))),
        ..Default::default()
    });
    p.slides = vec![Arc::new(s)];
    let mut z = zip::ZipArchive::new(Cursor::new(deckcraft_pptx::export(&p).expect("export"))).expect("zip");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..z.len() {
        let mut f = z.by_index(i).expect("entry");
        let name = f.name().to_string();
        let mut d = vec![];
        f.read_to_end(&mut d).expect("read");
        if name.starts_with("ppt/charts/chart") && name.ends_with(".xml") {
            d = xml.as_bytes().to_vec();
        }
        out.start_file(name, zip::write::SimpleFileOptions::default()).expect("start");
        out.write_all(&d).expect("write");
    }
    deckcraft_pptx::import(&out.finish().expect("finish").into_inner()).expect("import")
}

/// The red title ink's bounding box in slide points: (left, top, right, bottom).
fn title_ink(p: &Presentation) -> (f64, f64, f64, f64) {
    let img: Image = render_slide(p, 0, &RenderOpts { scale: SCALE, ..Default::default() });
    let (mut l, mut t, mut r, mut b) = (u32::MAX, u32::MAX, 0, 0);
    for y in 0..img.height {
        for x in 0..img.width {
            let i = ((y * img.width + x) * 4) as usize;
            let px = &img.pixels[i..i + 4];
            if px[0] > 180 && px[1] < 110 && px[2] < 110 {
                l = l.min(x);
                t = t.min(y);
                r = r.max(x);
                b = b.max(y);
            }
        }
    }
    assert!(l <= r, "no title ink found");
    (f64::from(l) / SCALE, f64::from(t) / SCALE, f64::from(r + 1) / SCALE, f64::from(b + 1) / SCALE)
}

#[test]
fn a_manual_title_starts_at_its_edge_position() {
    let (x, y) = (0.1, 0.05);
    let (l, t, _, _) = title_ink(&import(&chart_xml(Some((x, y)))));
    let (ex, ey) = (X0 + x * W, Y0 + y * H);
    // PowerPoint: text starts ~3 pt right of the position; allow 1..5 pt.
    assert!(l > ex + 1.0 && l < ex + 5.0, "title ink left {l} vs edge x {ex}");
    // The ink top lies inside the first line, below the position.
    assert!(t > ey && t < ey + 0.6 * SIZE, "title ink top {t} vs edge y {ey}");
    // It is not where the automatic (centred) title would be.
    let (al, _, _, _) = title_ink(&import(&chart_xml(None)));
    assert!((al - l).abs() > 20.0, "manual title drawn at the automatic position ({al} vs {l})");
}

#[test]
fn a_manual_title_moves_with_its_position() {
    let (l1, t1, _, _) = title_ink(&import(&chart_xml(Some((0.1, 0.05)))));
    let (l2, t2, _, _) = title_ink(&import(&chart_xml(Some((0.4, 0.15)))));
    assert!((l2 - l1 - 0.3 * W).abs() <= 1.0, "x shift {} vs {}", l2 - l1, 0.3 * W);
    assert!((t2 - t1 - 0.1 * H).abs() <= 1.0, "y shift {} vs {}", t2 - t1, 0.1 * H);
}

#[test]
fn a_manual_title_layout_survives_saving_an_edited_chart() {
    let mut p = import(&chart_xml(Some((0.25, 0.08))));
    let slide = Arc::make_mut(p.slides.get_mut(0).expect("slide"));
    let chart = slide
        .shapes
        .iter_mut()
        .find_map(|s| match &mut s.kind {
            ShapeKind::Chart(c) => Some(c),
            _ => None,
        })
        .expect("chart");
    *chart.series.get_mut(0).and_then(|s| s.values.get_mut(0)).expect("value") = Some(1.5);
    let saved = deckcraft_pptx::export(&p).expect("export");
    let before = title_ink(&p);
    let reopened = deckcraft_pptx::import(&saved).expect("import");
    let after = title_ink(&reopened);
    assert!((before.0 - after.0).abs() <= 0.5 && (before.1 - after.1).abs() <= 0.5, "{before:?} vs {after:?}");
    let x = X0 + 0.25 * W;
    assert!(after.0 > x + 1.0 && after.0 < x + 5.0, "reopened title left {} vs {x}", after.0);
}
