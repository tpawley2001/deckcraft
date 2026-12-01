//! Chart line dashes (`c:spPr/a:ln/a:prstDash` and `a:custDash`, ECMA-376 Part 1 §20.1.8.48 and
//! §20.1.8.21) are read, drawn and written back: a series line's and a gridline's dash survive a
//! save and a reopen, and a custom dash read from the chart part draws its dashes and gaps as
//! multiples of the line width.

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_engine::render::{Image, RenderOpts, render_slide};
use deckcraft_geom::Xfrm;
use deckcraft_model::chart::{Chart, ChartType};
use deckcraft_model::style::Dash;
use deckcraft_model::{ColorRef, LayoutType, Line, Presentation, Shape, ShapeId, ShapeKind, defaults};

const SCALE: f64 = 2.0;
/// The chart's frame on the slide, in points.
const FRAME: (f64, f64, f64, f64) = (40.0, 40.0, 480.0, 320.0);

fn deck(chart: Chart) -> Presentation {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let mut slide = defaults::new_slide(&mut p, layout).expect("slide");
    let id = ShapeId(p.alloc_id().expect("id"));
    let xfrm = Some(Xfrm::new(FRAME.0, FRAME.1, FRAME.2, FRAME.3));
    slide.shapes.push(Shape { id, name: "Chart".into(), xfrm, kind: ShapeKind::Chart(Box::new(chart)), ..Default::default() });
    p.slides.push(Arc::new(slide));
    p
}

fn chart_of(p: &Presentation) -> Chart {
    p.slides
        .iter()
        .flat_map(|s| &s.shapes)
        .find_map(|s| match &s.kind {
            ShapeKind::Chart(c) => Some(c.as_ref().clone()),
            _ => None,
        })
        .expect("chart")
}

/// A saved chart deck with its chart part replaced by `xml`, reopened.
fn with_chart_part(xml: &str) -> Presentation {
    let bytes = deckcraft_pptx::export(&deck(Chart::sample(ChartType::Line))).expect("export");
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

#[test]
fn series_and_gridline_dashes_survive_a_save_and_reopen() {
    let mut c = Chart::sample(ChartType::Line);
    c.gridlines = true;
    let dash = Dash::Preset { name: "dash".into() };
    let dot = Dash::Preset { name: "sysDot".into() };
    c.series[0].line = Some(Line { dash: Some(dash.clone()), ..Line::solid(ColorRef::rgb(deckcraft_color::Rgba::rgb(0x20, 0x40, 0xC0)), 3.0) });
    c.gridline_line = Some(Line { dash: Some(dot.clone()), ..Line::solid(ColorRef::rgb(deckcraft_color::Rgba::rgb(0xD9, 0xD9, 0xD9)), 0.75) });
    let back = chart_of(&deckcraft_pptx::import(&deckcraft_pptx::export(&deck(c)).expect("export")).expect("import"));
    assert_eq!(back.series[0].line.as_ref().and_then(|l| l.dash.clone()), Some(dash));
    assert_eq!(back.gridline_line.as_ref().and_then(|l| l.dash.clone()), Some(dot));
}

const BLUE: [u8; 3] = [0x20, 0x40, 0xC0];

fn painted(img: &Image, x: u32, y: u32) -> bool {
    let p = img.pixel(x, y);
    // Over half way from white to the series blue in its red channel, and blue-ish.
    u16::from(p[0]) < (255 + u16::from(BLUE[0])) / 2 && u16::from(p[2]) > u16::from(p[0]) + 40
}

#[test]
fn a_custom_dash_from_the_chart_part_draws_in_line_widths() {
    let xml = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><c:chart><c:autoTitleDeleted val="1"/><c:plotArea><c:layout/><c:lineChart><c:grouping val="standard"/><c:varyColors val="0"/><c:ser><c:idx val="0"/><c:order val="0"/><c:tx><c:v>S</c:v></c:tx><c:spPr><a:ln w="38100"><a:solidFill><a:srgbClr val="2040C0"/></a:solidFill><a:custDash><a:ds d="200000" sp="100000"/></a:custDash></a:ln></c:spPr><c:marker><c:symbol val="none"/></c:marker><c:cat><c:strLit><c:ptCount val="3"/><c:pt idx="0"><c:v>A</c:v></c:pt><c:pt idx="1"><c:v>B</c:v></c:pt><c:pt idx="2"><c:v>C</c:v></c:pt></c:strLit></c:cat><c:val><c:numLit><c:ptCount val="3"/><c:pt idx="0"><c:v>2</c:v></c:pt><c:pt idx="1"><c:v>2</c:v></c:pt><c:pt idx="2"><c:v>2</c:v></c:pt></c:numLit></c:val></c:ser><c:marker val="1"/><c:axId val="1"/><c:axId val="2"/></c:lineChart><c:catAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="1"/><c:axPos val="b"/><c:crossAx val="2"/></c:catAx><c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/><c:max val="4"/><c:min val="0"/></c:scaling><c:delete val="1"/><c:axPos val="l"/><c:crossAx val="1"/></c:valAx></c:plotArea><c:plotVisOnly val="1"/></c:chart></c:chartSpace>"#;
    let p = with_chart_part(xml);
    let line = chart_of(&p).series[0].line.clone().expect("series line");
    let dash = line.dash.clone().expect("dash read");
    assert_eq!(dash, Dash::Custom { pattern: vec![(2.0, 1.0)] });
    let w = line.width.expect("width");
    let img = render_slide(&p, 0, &RenderOpts { scale: SCALE, ..Default::default() });
    let (x0, x1) = ((FRAME.0 * SCALE) as u32, ((FRAME.0 + FRAME.2) * SCALE) as u32);
    let mid = (x0 + x1) / 2;
    // The row through the line's middle, in a column where a dash is drawn.
    let rows: Vec<u32> =
        (mid..mid + 40).map(|x| (0..img.height).filter(|&y| painted(&img, x, y)).collect::<Vec<u32>>()).find(|r| !r.is_empty()).expect("line");
    let y = (rows[0] + rows[rows.len() - 1]) / 2;
    let row: Vec<bool> = (x0..x1).map(|x| painted(&img, x, y)).collect();
    let first = row.iter().position(|v| *v).expect("painted");
    let last = row.iter().rposition(|v| *v).expect("painted");
    let (mut runs, mut gaps) = (vec![], vec![]);
    let mut i = first;
    while i <= last {
        let on = row[i];
        let start = i;
        while i <= last && row[i] == on {
            i += 1;
        }
        if on { runs.push(i - start) } else { gaps.push(i - start) }
    }
    let pattern = dash.pattern();
    let (want_run, want_gap) = (pattern[0] * w * SCALE, pattern[1] * w * SCALE);
    assert!(runs.len() > 5 && gaps.len() > 5, "runs {runs:?} gaps {gaps:?}");
    for (r, g) in runs.iter().zip(&gaps).take(4) {
        assert!((*r as f64 - want_run).abs() <= 1.5, "dash {r} px, expected {want_run}");
        assert!((*g as f64 - want_gap).abs() <= 1.5, "gap {g} px, expected {want_gap}");
    }
}
