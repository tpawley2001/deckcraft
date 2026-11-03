//! Exploded pie slices (`c:ser/c:explosion` for every slice, `c:dPt/c:explosion` for one; ECMA-376
//! Part 1 §21.2.2.61, a percentage of the radius): each exploded slice is drawn moved out from the
//! centre along its bisector, and the setting survives a save. python-pptx's `cht-chart-type` deck
//! has a series-level `explosion val="25"` pie that PowerPoint draws with the slices apart.

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_engine::render::{RenderOpts, render_slide};
use deckcraft_geom::Xfrm;
use deckcraft_model::chart::{Chart, ChartType};
use deckcraft_model::{LayoutType, Presentation, Shape, ShapeId, ShapeKind, defaults};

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
    deckcraft_pptx::import(&out.finish().expect("finish").into_inner()).expect("import")
}

const FILLS: [&str; 4] = ["0000FF", "FF0000", "00C000", "FF00FF"];

/// A pie of four equal slices (blue, red, green, magenta; first slice from 12 o'clock), with
/// `ser_extra` after the series' `c:spPr` (e.g. a series `c:explosion`) and `dpt_extra` inside the
/// red slice's `c:dPt` (e.g. its own `c:explosion`).
fn pie_xml(ser_extra: &str, dpt_extra: &str) -> String {
    let dpts: String = FILLS
        .iter()
        .enumerate()
        .map(|(i, f)| {
            let extra = if i == 1 { dpt_extra } else { "" };
            format!(r#"<c:dPt><c:idx val="{i}"/><c:bubble3D val="0"/>{extra}<c:spPr><a:solidFill><a:srgbClr val="{f}"/></a:solidFill><a:ln><a:noFill/></a:ln></c:spPr></c:dPt>"#)
        })
        .collect();
    let pts = |vals: &[&str]| -> String { vals.iter().enumerate().map(|(i, v)| format!(r#"<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>"#)).collect() };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><c:chart><c:autoTitleDeleted val="1"/><c:plotArea><c:layout/><c:pieChart><c:varyColors val="1"/><c:ser><c:idx val="0"/><c:order val="0"/><c:tx><c:v>S</c:v></c:tx><c:spPr><a:ln><a:noFill/></a:ln></c:spPr>{ser_extra}{dpts}<c:cat><c:strLit><c:ptCount val="4"/>{cats}</c:strLit></c:cat><c:val><c:numLit><c:formatCode>General</c:formatCode><c:ptCount val="4"/>{vals}</c:numLit></c:val></c:ser><c:firstSliceAng val="0"/></c:pieChart></c:plotArea><c:plotVisOnly val="1"/></c:chart></c:chartSpace>"#,
        cats = pts(&["A", "B", "C", "D"]),
        vals = pts(&["1", "1", "1", "1"]),
    )
}

fn hue(px: &[u8]) -> Option<usize> {
    let (r, g, b) = (px[0], px[1], px[2]);
    match () {
        _ if r < 60 && g < 60 && b > 200 => Some(0),
        _ if r > 200 && g < 60 && b < 60 => Some(1),
        _ if r < 60 && g > 150 && b < 60 => Some(2),
        _ if r > 200 && g < 60 && b > 200 => Some(3),
        _ => None,
    }
}

/// Per slice colour: (pixel count, mean x, mean y), and the bounding box centre of all slices.
fn slices(p: &Presentation) -> ([(usize, f64, f64); 4], (f64, f64)) {
    let img = render_slide(p, 0, &RenderOpts { scale: 2.0, ..Default::default() });
    let mut acc = [(0usize, 0.0f64, 0.0f64); 4];
    let (mut x0, mut x1, mut y0, mut y1) = (u32::MAX, 0, u32::MAX, 0);
    for y in 0..img.height {
        for x in 0..img.width {
            if let Some(i) = hue(img.pixel(x, y).as_slice()) {
                acc[i].0 += 1;
                acc[i].1 += f64::from(x);
                acc[i].2 += f64::from(y);
                (x0, x1, y0, y1) = (x0.min(x), x1.max(x), y0.min(y), y1.max(y));
            }
        }
    }
    for a in &mut acc {
        assert!(a.0 > 100, "every slice is drawn");
        a.1 /= a.0 as f64;
        a.2 /= a.0 as f64;
    }
    (acc, ((f64::from(x0) + f64::from(x1)) / 2.0, (f64::from(y0) + f64::from(y1)) / 2.0))
}

fn coloured_at(p: &Presentation, at: (f64, f64)) -> bool {
    let img = render_slide(p, 0, &RenderOpts { scale: 2.0, ..Default::default() });
    hue(img.pixel(at.0.round() as u32, at.1.round() as u32).as_slice()).is_some()
}

/// Points 6 px (at 2 px per point) from the centre along each slice's bisector (the diagonals):
/// inside every slice of a closed pie, clear of the antialiased edges where slices meet.
const NEAR_CENTRE: [(f64, f64); 4] = [(6.0, -6.0), (6.0, 6.0), (-6.0, 6.0), (-6.0, -6.0)];

#[test]
fn an_unexploded_pie_is_solid_at_its_centre() {
    let p = with_chart_part(&pie_xml("", ""));
    let (_, c) = slices(&p);
    for (dx, dy) in NEAR_CENTRE {
        assert!(coloured_at(&p, (c.0 + dx, c.1 + dy)), "slices meet at the centre: ({dx}, {dy}) px is a slice");
    }
}

#[test]
fn series_explosion_pulls_every_slice_out() {
    let p = with_chart_part(&pie_xml(r#"<c:explosion val="25"/>"#, ""));
    let (_, c) = slices(&p);
    // All four slices moved out along their bisectors by a quarter of the radius: next to the
    // centre there is only background.
    for (dx, dy) in NEAR_CENTRE {
        assert!(!coloured_at(&p, (c.0 + dx, c.1 + dy)), "the centre of an exploded pie is background at ({dx}, {dy}) px");
    }
}

#[test]
fn a_data_point_explosion_moves_only_that_slice() {
    let plain = with_chart_part(&pie_xml("", ""));
    let one = with_chart_part(&pie_xml("", r#"<c:explosion val="30"/>"#));
    let (a, _) = slices(&plain);
    let (b, _) = slices(&one);
    // Slice 1 (red) spans 3 to 6 o'clock: its bisector points down and to the right. Measure it from
    // the pie's own centre, found from the slices that stay put (blue 12-3, green 6-9, magenta
    // 9-12 sit symmetrically about it, each `k` px out along both axes), not from the bounding
    // box, which grows towards the exploded slice.
    let centre = |s: &[(usize, f64, f64); 4]| ((s[0].1 + s[3].1) / 2.0, (s[3].2 + s[2].2) / 2.0, (s[0].1 - s[3].1) / 2.0);
    let (cx, cy, k) = centre(&b);
    let (rx, ry) = (b[1].1 - cx - k, b[1].2 - cy - k);
    assert!(rx > 3.0 && ry > 3.0, "the red slice sits further out along its bisector than its neighbours: ({rx:.1}, {ry:.1}) px");
    // Unexploded, red sits as far out as the others.
    let (cx, cy, k) = centre(&a);
    let (rx, ry) = (a[1].1 - cx - k, a[1].2 - cy - k);
    assert!(rx.abs() < 1.5 && ry.abs() < 1.5, "a closed pie's slices sit symmetrically: ({rx:.1}, {ry:.1}) px");
    // The other slices stay together: the blue, green and magenta slices still meet at one point,
    // so the gap between blue (12-3) and magenta (9-12) at 12 o'clock stays closed.
    let blue_magenta = |s: &[(usize, f64, f64); 4]| ((s[0].1 - s[3].1).powi(2) + (s[0].2 - s[3].2).powi(2)).sqrt();
    let ratio = blue_magenta(&b) / blue_magenta(&a);
    assert!(ratio < 1.0 + 1e-6, "unexploded slices keep their relative place (ratio {ratio:.3})");
}

#[test]
fn explosion_survives_a_save() {
    for (ser, dpt) in [(r#"<c:explosion val="25"/>"#, ""), ("", r#"<c:explosion val="30"/>"#)] {
        let p = with_chart_part(&pie_xml(ser, dpt));
        let again = deckcraft_pptx::import(&deckcraft_pptx::export(&p).expect("export")).expect("import");
        let before = render_slide(&p, 0, &RenderOpts { scale: 1.0, ..Default::default() });
        let after = render_slide(&again, 0, &RenderOpts { scale: 1.0, ..Default::default() });
        assert!(before.pixels == after.pixels, "series {ser:?} / point {dpt:?}: the saved pie draws the same");
        let c: &Chart =
            again.slides[0].shapes.iter().find_map(|s| if let ShapeKind::Chart(c) = &s.kind { Some(c.as_ref()) } else { None }).expect("chart");
        assert_eq!(c.kind, ChartType::Pie);
    }
}
