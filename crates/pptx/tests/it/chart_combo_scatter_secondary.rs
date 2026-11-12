//! A combo chart whose `c:scatterChart` group sits on its own pair of value axes (a vertical one on
//! the right, a horizontal one on top), next to a percent-stacked column group on the primary axes.
//! PowerPoint draws the scatter's markers against the secondary axes and reserves a label row above
//! the plot for the top x axis. Expected positions were measured from PowerPoint's own PDF export
//! of a deck with this frame, text size and axes (points from the chart frame's top-left).

use std::io::{Cursor, Read, Write};

use deckcraft_engine::render::{Image, RenderOpts, render_slide};
use deckcraft_geom::Xfrm;
use deckcraft_model::chart::{Chart, ChartType};
use deckcraft_model::{Presentation, Shape, ShapeKind, defaults};

const NS: &str =
    r#"xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#;
const SCALE: f64 = 4.0;
const X0: f64 = 40.0;
const Y0: f64 = 40.0;
const W: f64 = 408.24;
const H: f64 = 192.78;

fn pts(vals: &[&str]) -> String {
    vals.iter().enumerate().map(|(i, v)| format!(r#"<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>"#)).collect()
}

fn cats() -> String {
    format!(
        r#"<c:strRef><c:f>Sheet1!$A$2:$A$5</c:f><c:strCache><c:ptCount val="4"/>{}</c:strCache></c:strRef>"#,
        pts(&["Category 1", "Category 2", "Category 3", "Category 4"])
    )
}

fn nums(col: &str, vals: &[&str]) -> String {
    format!(
        r#"<c:numRef><c:f>Sheet1!${col}$2:${col}$5</c:f><c:numCache><c:formatCode>General</c:formatCode><c:ptCount val="4"/>{}</c:numCache></c:numRef>"#,
        pts(vals)
    )
}

fn bar_ser(idx: usize, col: &str, rgb: &str, vals: &[&str]) -> String {
    format!(
        r#"<c:ser><c:idx val="{idx}"/><c:order val="{idx}"/><c:tx><c:v>S{idx}</c:v></c:tx><c:spPr><a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill><a:ln><a:noFill/></a:ln></c:spPr><c:invertIfNegative val="0"/><c:cat>{}</c:cat><c:val>{}</c:val></c:ser>"#,
        cats(),
        nums(col, vals)
    )
}

fn chart_xml() -> String {
    let grid = r#"<c:majorGridlines><c:spPr><a:ln w="9525"><a:solidFill><a:srgbClr val="D9D9D9"/></a:solidFill></a:ln></c:spPr></c:majorGridlines>"#;
    let txpr = r#"<c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz="1197"><a:solidFill><a:srgbClr val="595959"/></a:solidFill></a:defRPr></a:pPr><a:endParaRPr lang="en-US"/></a:p></c:txPr>"#;
    let scatter = format!(
        r#"<c:ser><c:idx val="2"/><c:order val="2"/><c:tx><c:v>S2</c:v></c:tx><c:spPr><a:ln w="25400"><a:noFill/></a:ln></c:spPr><c:marker><c:symbol val="circle"/><c:size val="8"/><c:spPr><a:solidFill><a:srgbClr val="602320"/></a:solidFill><a:ln><a:noFill/></a:ln></c:spPr></c:marker><c:xVal>{}</c:xVal><c:yVal>{}</c:yVal><c:smooth val="0"/></c:ser>"#,
        cats(),
        nums("D", &["44", "77", "79", "20"])
    );
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><c:chartSpace {NS}><c:chart><c:autoTitleDeleted val="1"/><c:plotArea><c:layout/><c:barChart><c:barDir val="col"/><c:grouping val="percentStacked"/><c:varyColors val="0"/>{}{}<c:gapWidth val="150"/><c:overlap val="100"/><c:axId val="10"/><c:axId val="20"/></c:barChart><c:scatterChart><c:scatterStyle val="lineMarker"/><c:varyColors val="0"/>{scatter}<c:axId val="40"/><c:axId val="30"/></c:scatterChart><c:catAx><c:axId val="10"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="b"/><c:numFmt formatCode="General" sourceLinked="1"/><c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/><c:crossAx val="20"/><c:crosses val="autoZero"/><c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/></c:catAx><c:valAx><c:axId val="20"/><c:scaling><c:orientation val="minMax"/><c:max val="1"/></c:scaling><c:delete val="0"/><c:axPos val="l"/>{grid}<c:numFmt formatCode="0%" sourceLinked="1"/><c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/><c:crossAx val="10"/><c:crosses val="autoZero"/><c:crossBetween val="between"/><c:majorUnit val="0.2"/></c:valAx><c:valAx><c:axId val="30"/><c:scaling><c:orientation val="minMax"/><c:max val="100"/></c:scaling><c:delete val="0"/><c:axPos val="r"/><c:numFmt formatCode="General" sourceLinked="1"/><c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="none"/><c:crossAx val="40"/><c:crosses val="max"/><c:crossBetween val="midCat"/></c:valAx><c:valAx><c:axId val="40"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="t"/><c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/><c:crossAx val="30"/><c:crosses val="max"/><c:crossBetween val="midCat"/></c:valAx></c:plotArea><c:plotVisOnly val="1"/></c:chart>{txpr}</c:chartSpace>"#,
        bar_ser(0, "B", "DC6900", &["0.44", "0.77", "0.79", "0.2"]),
        bar_ser(1, "C", "FFB600", &["0.56", "0.23", "0.21", "0.8"]),
    )
}

/// A deck whose one chart part is `xml` (a column chart is exported, its part replaced, re-imported).
fn import(xml: &str) -> Presentation {
    let mut p = defaults::new_presentation(None);
    let layout = defaults::layout_of_kind(&p, deckcraft_model::LayoutType::Blank).unwrap_or_default();
    let mut s = defaults::new_slide(&mut p, layout).expect("slide");
    s.shapes.push(Shape {
        xfrm: Some(Xfrm::new(X0, Y0, W, H)),
        kind: ShapeKind::Chart(Box::new(Chart::sample(ChartType::Column))),
        ..Default::default()
    });
    p.slides = vec![std::sync::Arc::new(s)];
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
    let mut p = deckcraft_pptx::import(&out.finish().expect("finish").into_inner()).expect("import");
    // PowerPoint measured these with Arial chart text; Arial resolves to a metric-compatible font.
    for m in &mut p.masters {
        std::sync::Arc::make_mut(m).theme.fonts.minor.latin = "Arial".to_string();
    }
    p
}

fn render() -> Image {
    render_slide(&import(&chart_xml()), 0, &RenderOpts { scale: SCALE, ..Default::default() })
}

fn near(p: [u8; 4], rgb: [u8; 3], tol: u8) -> bool {
    (0..3).all(|i| p[i].abs_diff(rgb[i]) <= tol)
}

/// Rows (points from the frame top) whose longest D9D9D9 run is longer than 300 pt.
fn gridline_rows(img: &Image) -> Vec<f64> {
    let px = |v: f64| (v * SCALE) as u32;
    let (fx0, fx1) = (px(X0), px(X0 + W).min(img.width - 1));
    let (fy0, fy1) = (px(Y0), px(Y0 + H).min(img.height - 1));
    let mut rows = vec![];
    for y in fy0..fy1 {
        let (mut run, mut best) = (0u32, 0u32);
        for x in fx0..fx1 {
            if near(img.pixel(x, y), [217, 217, 217], 4) {
                run += 1;
                best = best.max(run);
            } else {
                run = 0;
            }
        }
        if f64::from(best) / SCALE > 300.0 {
            rows.push((f64::from(y) + 0.5) / SCALE - Y0);
        }
    }
    rows
}

#[test]
fn the_plot_leaves_a_label_row_for_the_top_x_axis() {
    let img = render();
    let rows = gridline_rows(&img);
    assert!(!rows.is_empty(), "no gridlines found");
    let top = rows.iter().copied().filter(|y| *y < 100.0).collect::<Vec<_>>();
    let bottom = rows.iter().copied().filter(|y| *y >= 100.0).collect::<Vec<_>>();
    assert!(!top.is_empty(), "gridline rows {rows:?}");
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
    let t = mean(&top[..top.len().min(4)]);
    assert!((t - 26.85).abs() <= 1.5, "top (100%) gridline at {t:.2} pt, PowerPoint 26.85 (rows {rows:?})");
    // The 0% gridline may sit under the bars' bottom edge; where it shows, it stays where PowerPoint
    // has it (the plot shrinks from the top, not the bottom).
    if !bottom.is_empty() {
        let b = mean(&bottom[bottom.len().saturating_sub(4)..]);
        assert!((b - 165.5).abs() <= 2.0, "bottom (0%) gridline at {b:.2} pt, PowerPoint 165.5 (rows {rows:?})");
    }
}

#[test]
fn the_scatter_markers_follow_the_secondary_axes() {
    let img = render();
    let px = |v: f64| (v * SCALE) as u32;
    // Centroid of 602320 pixels in a 12 pt box around each expected marker centre.
    let expected = [(117.25, 104.89), (186.20, 59.38), (255.39, 56.33), (324.41, 138.10)];
    let mut found = vec![];
    for (ex, ey) in expected {
        let (mut sx, mut sy, mut n) = (0.0, 0.0, 0.0);
        for y in px(Y0 + ey - 12.0)..px(Y0 + ey + 12.0).min(img.height - 1) {
            for x in px(X0 + ex - 12.0)..px(X0 + ex + 12.0).min(img.width - 1) {
                if near(img.pixel(x, y), [0x60, 0x23, 0x20], 6) {
                    sx += f64::from(x) + 0.5;
                    sy += f64::from(y) + 0.5;
                    n += 1.0;
                }
            }
        }
        found.push(if n > 50.0 { Some((sx / n / SCALE - X0, sy / n / SCALE - Y0)) } else { None });
    }
    for ((ex, ey), f) in expected.iter().zip(&found) {
        let Some((x, y)) = f else { panic!("no marker near ({ex}, {ey}); found {found:?}") };
        assert!((x - ex).abs() <= 2.0 && (y - ey).abs() <= 2.0, "marker at ({x:.2}, {y:.2}), PowerPoint ({ex}, {ey}); all {found:?}");
    }
}
