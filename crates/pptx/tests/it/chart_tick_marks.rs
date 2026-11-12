//! Axis tick marks (`c:majorTickMark`, ECMA-376 Part 1 §21.2.2.95: none, in, out, cross): PowerPoint
//! draws outside ticks 5.5 pt long in the axis' own line, at the category boundaries of a category
//! axis (`c:crossBetween val="between"`) and at each major value of a value axis. The axis lines
//! here are red so the ticks can be found in pixels.

use std::io::{Cursor, Read, Write};

use deckcraft_engine::render::{Image, RenderOpts, render_slide};
use deckcraft_geom::Xfrm;
use deckcraft_model::chart::{Chart, ChartType};
use deckcraft_model::{Presentation, Shape, ShapeKind, defaults};

const NS: &str =
    r#"xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#;
const SCALE: f64 = 2.0;
const X0: f64 = 40.0;
const Y0: f64 = 40.0;
const W: f64 = 480.0;
const H: f64 = 300.0;
const RED_LINE: &str = r#"<c:spPr><a:ln w="12700"><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill></a:ln></c:spPr>"#;

fn pts(vals: &[&str]) -> String {
    vals.iter().enumerate().map(|(i, v)| format!(r#"<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>"#)).collect()
}

fn nums(vals: &[&str]) -> String {
    format!(
        r#"<c:numRef><c:f>Sheet1!$B$2</c:f><c:numCache><c:formatCode>General</c:formatCode><c:ptCount val="{}"/>{}</c:numCache></c:numRef>"#,
        vals.len(),
        pts(vals)
    )
}

/// A clustered column chart, 4 categories with values 1..4; `cat_tick` / `val_tick` are the axes'
/// `c:majorTickMark` values; `red_cat` / `red_val` give that axis a red 1 pt line.
fn column_xml(cat_tick: &str, val_tick: &str, red_cat: bool, red_val: bool) -> String {
    let cats =
        format!(r#"<c:strRef><c:f>Sheet1!$A$2:$A$5</c:f><c:strCache><c:ptCount val="4"/>{}</c:strCache></c:strRef>"#, pts(&["A", "B", "C", "D"]));
    let ser = format!(
        r#"<c:ser><c:idx val="0"/><c:order val="0"/><c:tx><c:v>S</c:v></c:tx><c:spPr><a:solidFill><a:srgbClr val="4472C4"/></a:solidFill></c:spPr><c:invertIfNegative val="0"/><c:cat>{cats}</c:cat><c:val>{}</c:val></c:ser>"#,
        nums(&["1", "2", "3", "4"])
    );
    let cat_line = if red_cat { RED_LINE } else { "" };
    let val_line = if red_val { RED_LINE } else { "" };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><c:chartSpace {NS}><c:chart><c:autoTitleDeleted val="1"/><c:plotArea><c:layout/><c:barChart><c:barDir val="col"/><c:grouping val="clustered"/><c:varyColors val="0"/>{ser}<c:gapWidth val="219"/><c:axId val="10"/><c:axId val="20"/></c:barChart><c:catAx><c:axId val="10"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="b"/><c:numFmt formatCode="General" sourceLinked="1"/><c:majorTickMark val="{cat_tick}"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/>{cat_line}<c:crossAx val="20"/><c:crosses val="autoZero"/><c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/></c:catAx><c:valAx><c:axId val="20"/><c:scaling><c:orientation val="minMax"/><c:max val="4"/><c:min val="0"/></c:scaling><c:delete val="0"/><c:axPos val="l"/><c:numFmt formatCode="General" sourceLinked="1"/><c:majorTickMark val="{val_tick}"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/>{val_line}<c:crossAx val="10"/><c:crosses val="autoZero"/><c:crossBetween val="between"/><c:majorUnit val="1"/></c:valAx></c:plotArea><c:plotVisOnly val="1"/></c:chart></c:chartSpace>"#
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
    deckcraft_pptx::import(&out.finish().expect("finish").into_inner()).expect("import")
}

fn render(p: &Presentation) -> Image {
    render_slide(p, 0, &RenderOpts { scale: SCALE, ..Default::default() })
}

fn red(p: [u8; 4]) -> bool {
    p[0] > 200 && p[1] < 80 && p[2] < 80
}

/// The red axis line's row (most red pixels), then the red runs hanging below it: (x in pt from the
/// frame's left, length in pt) of each tick.
fn ticks_below_horizontal_axis(img: &Image) -> Vec<(f64, f64)> {
    let px = |v: f64| (v * SCALE) as u32;
    let (fx0, fx1) = (px(X0), px(X0 + W).min(img.width - 1));
    let (fy0, fy1) = (px(Y0), px(Y0 + H).min(img.height - 1));
    let row = (fy0..fy1).max_by_key(|&y| (fx0..fx1).filter(|&x| red(img.pixel(x, y))).count()).expect("rows");
    assert!((fx0..fx1).filter(|&x| red(img.pixel(x, row))).count() as f64 / SCALE > 200.0, "no red axis line");
    let below = row + px(1.0);
    let mut cols = vec![];
    for x in fx0..fx1 {
        let mut len = 0;
        while below + len < fy1 && red(img.pixel(x, below + len)) {
            len += 1;
        }
        if len > 0 {
            cols.push((f64::from(x), f64::from(len)));
        }
    }
    group(cols, (f64::from(below) - f64::from(row)) / SCALE).into_iter().map(|(x, l)| (x / SCALE - X0, l)).collect()
}

/// The red axis line's column, then the red runs left of it: (y in pt from the frame's top, length).
fn ticks_left_of_vertical_axis(img: &Image) -> Vec<(f64, f64)> {
    let px = |v: f64| (v * SCALE) as u32;
    let (fx0, fx1) = (px(X0), px(X0 + W).min(img.width - 1));
    let (fy0, fy1) = (px(Y0), px(Y0 + H).min(img.height - 1));
    let col = (fx0..fx1).max_by_key(|&x| (fy0..fy1).filter(|&y| red(img.pixel(x, y))).count()).expect("cols");
    assert!((fy0..fy1).filter(|&y| red(img.pixel(col, y))).count() as f64 / SCALE > 150.0, "no red axis line");
    let left = col.saturating_sub(px(1.0));
    let mut rows = vec![];
    for y in fy0..fy1 {
        let mut len = 0;
        while left >= fx0 + len && red(img.pixel(left - len, y)) {
            len += 1;
        }
        if len > 0 {
            rows.push((f64::from(y), f64::from(len)));
        }
    }
    group(rows, (f64::from(col) - f64::from(left)) / SCALE).into_iter().map(|(y, l)| (y / SCALE - Y0, l)).collect()
}

/// Neighbouring pixel runs are one tick: its centre (pixels) and its length in points (plus the
/// skipped gap next to the axis line).
fn group(runs: Vec<(f64, f64)>, gap: f64) -> Vec<(f64, f64)> {
    let mut out: Vec<Vec<(f64, f64)>> = vec![];
    for r in runs {
        match out.last_mut() {
            Some(g) if r.0 - g.last().map_or(r.0, |l| l.0) <= 1.0 => g.push(r),
            _ => out.push(vec![r]),
        }
    }
    out.iter()
        .map(|g| {
            let c = g.iter().map(|r| r.0).sum::<f64>() / g.len() as f64 + 0.5;
            let l = g.iter().map(|r| r.1).fold(0.0, f64::max) / SCALE + gap;
            (c, l)
        })
        .collect()
}

fn evenly_spaced(xs: &[f64]) {
    let gaps: Vec<f64> = xs.windows(2).map(|w| w[1] - w[0]).collect();
    let mean = gaps.iter().sum::<f64>() / gaps.len().max(1) as f64;
    for g in &gaps {
        assert!((g - mean).abs() <= 1.5, "uneven tick spacing {gaps:?} (ticks {xs:?})");
    }
}

#[test]
fn category_axis_out_ticks_are_drawn_at_category_boundaries() {
    let ticks = ticks_below_horizontal_axis(&render(&import(&column_xml("out", "none", true, false))));
    assert_eq!(ticks.len(), 5, "4 categories: 5 boundary ticks, found {ticks:?}");
    for (_, len) in &ticks {
        assert!((4.5..=6.5).contains(len), "tick length {len} pt, PowerPoint 5.5 ({ticks:?})");
    }
    evenly_spaced(&ticks.iter().map(|t| t.0).collect::<Vec<_>>());
}

#[test]
fn category_axis_without_ticks_draws_none() {
    // Guard.
    let ticks = ticks_below_horizontal_axis(&render(&import(&column_xml("none", "none", true, false))));
    assert!(ticks.is_empty(), "{ticks:?}");
}

#[test]
fn value_axis_with_its_own_line_keeps_out_ticks() {
    let ticks = ticks_left_of_vertical_axis(&render(&import(&column_xml("none", "out", false, true))));
    assert_eq!(ticks.len(), 5, "0..4 by 1: 5 ticks, found {ticks:?}");
    for (_, len) in &ticks {
        assert!((4.5..=6.5).contains(len), "tick length {len} pt, PowerPoint 5.5 ({ticks:?})");
    }
    evenly_spaced(&ticks.iter().map(|t| t.0).collect::<Vec<_>>());
}
