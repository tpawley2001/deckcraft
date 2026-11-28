//! A chart legend placed by hand (`c:legend/c:layout/c:manualLayout`, ECMA-376 Part 1 §21.2.2.95,
//! with `c:xMode`/`c:yMode` "edge", §21.2.2.209/.211: x, y, w, h are the legend box as fractions of
//! the chart frame) is drawn inside that box: one row when the entries fit side by side, else one
//! column, centred both ways. Expected positions are measured on PowerPoint's PDF export of two real
//! decks with the same frames and boxes (a wide box over the plot, and a tall box at the right), and
//! the layout survives saving an edited chart.
use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_engine::render::{Image, RenderOpts, render_slide};
use deckcraft_geom::Xfrm;
use deckcraft_model::chart::{Chart, ChartType};
use deckcraft_model::{Presentation, Shape, ShapeKind, defaults};

const SCALE: f64 = 4.0;
const COLOURS: [&str; 3] = ["0000FF", "FF0000", "00B050"];

/// A chart frame on the slide, in points.
#[derive(Clone, Copy)]
struct Frame {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

/// Case 1 (wide box, two 12 pt entries): frame and box of the measured deck.
const WIDE: Frame = Frame { x: 57.0, y: 99.0, w: 597.625, h: 425.25 };
const WIDE_BOX: [f64; 4] = [0.263_089, 0.024_896, 0.418_596, 0.090_729];
/// Case 2 (tall box, three 17 pt entries).
const TALL: Frame = Frame { x: 155.25, y: 132.375, w: 409.5, h: 275.25 };
const TALL_BOX: [f64; 4] = [0.807_836, 0.355_742, 0.186_567, 0.296_919];

/// A clustered column chart with `names.len()` series (blue, red, green), axes deleted, the plot
/// area at `plot` (inner, edge) and a right legend whose layout is `legend_layout` (raw XML).
fn chart_xml(names: &[&str], size_hundredths: u32, plot: [f64; 4], legend_layout: &str) -> String {
    let mut sers = String::new();
    for (i, n) in names.iter().enumerate() {
        sers.push_str(&format!(
            r#"<c:ser><c:idx val="{i}"/><c:order val="{i}"/><c:tx><c:v>{n}</c:v></c:tx><c:spPr><a:solidFill><a:srgbClr val="{c}"/></a:solidFill></c:spPr><c:cat><c:strLit><c:ptCount val="2"/><c:pt idx="0"><c:v>A</c:v></c:pt><c:pt idx="1"><c:v>B</c:v></c:pt></c:strLit></c:cat><c:val><c:numLit><c:ptCount val="2"/><c:pt idx="0"><c:v>1</c:v></c:pt><c:pt idx="1"><c:v>2</c:v></c:pt></c:numLit></c:val></c:ser>"#,
            c = COLOURS[i]
        ));
    }
    let [px, py, pw, ph] = plot;
    format!(
        r#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><c:chart><c:autoTitleDeleted val="1"/><c:plotArea><c:layout><c:manualLayout><c:layoutTarget val="inner"/><c:xMode val="edge"/><c:yMode val="edge"/><c:x val="{px}"/><c:y val="{py}"/><c:w val="{pw}"/><c:h val="{ph}"/></c:manualLayout></c:layout><c:barChart><c:barDir val="col"/><c:grouping val="clustered"/><c:varyColors val="0"/>{sers}<c:gapWidth val="150"/><c:axId val="1"/><c:axId val="2"/></c:barChart><c:catAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="1"/><c:axPos val="b"/><c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/><c:crossAx val="2"/><c:crosses val="autoZero"/><c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/><c:noMultiLvlLbl val="0"/></c:catAx><c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="1"/><c:axPos val="l"/><c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/><c:crossAx val="1"/><c:crosses val="autoZero"/><c:crossBetween val="between"/></c:valAx></c:plotArea><c:legend><c:legendPos val="r"/>{legend_layout}<c:overlay val="0"/><c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz="{size_hundredths}"><a:solidFill><a:srgbClr val="404040"/></a:solidFill></a:defRPr></a:pPr><a:endParaRPr lang="en-US"/></a:p></c:txPr></c:legend><c:plotVisOnly val="1"/></c:chart></c:chartSpace>"#
    )
}

fn edge(b: [f64; 4]) -> String {
    format!(
        r#"<c:layout><c:manualLayout><c:xMode val="edge"/><c:yMode val="edge"/><c:x val="{}"/><c:y val="{}"/><c:w val="{}"/><c:h val="{}"/></c:manualLayout></c:layout>"#,
        b[0], b[1], b[2], b[3]
    )
}

/// Case 1's chart: plot pushed below the top 30% of the frame, so only legend keys are up there.
fn wide_xml(layout: &str) -> String {
    chart_xml(&["2005", "1995"], 1200, [0.067, 0.32, 0.9, 0.6], layout)
}

/// Case 2's chart: plot in the left 70% of the frame, so only legend keys are right of it.
fn tall_xml(layout: &str) -> String {
    chart_xml(&["East", "West", "North"], 1700, [0.05, 0.05, 0.65, 0.85], layout)
}

fn import(xml: &str, f: Frame) -> Presentation {
    let mut p = defaults::new_presentation(None);
    let layout = defaults::layout_of_kind(&p, deckcraft_model::LayoutType::Blank).unwrap_or_default();
    let mut s = defaults::new_slide(&mut p, layout).expect("slide");
    s.shapes.push(Shape {
        xfrm: Some(Xfrm::new(f.x, f.y, f.w, f.h)),
        kind: ShapeKind::Chart(Box::new(Chart::sample(ChartType::Column))),
        ..Default::default()
    });
    p.slides = vec![Arc::new(s)];
    let mut z = zip::ZipArchive::new(Cursor::new(deckcraft_pptx::export(&p).expect("export"))).expect("zip");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..z.len() {
        let mut e = z.by_index(i).expect("entry");
        let name = e.name().to_string();
        let mut d = vec![];
        e.read_to_end(&mut d).expect("read");
        if name.starts_with("ppt/charts/chart") && name.ends_with(".xml") {
            d = xml.as_bytes().to_vec();
        }
        out.start_file(name, zip::write::SimpleFileOptions::default()).expect("start");
        out.write_all(&d).expect("write");
    }
    deckcraft_pptx::import(&out.finish().expect("finish").into_inner()).expect("import")
}

/// A legend key found on the render: its colour index (into `COLOURS`) and its box in slide points.
#[derive(Debug, Clone, Copy)]
struct Key {
    colour: usize,
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
}

impl Key {
    fn cx(&self) -> f64 {
        (self.left + self.right) / 2.0
    }
    fn cy(&self) -> f64 {
        (self.top + self.bottom) / 2.0
    }
}

fn colour_of(px: &[u8]) -> Option<usize> {
    let (r, g, b) = (px[0], px[1], px[2]);
    if b > 200 && r < 60 && g < 60 {
        Some(0)
    } else if r > 200 && g < 60 && b < 60 {
        Some(1)
    } else if g > 140 && r < 60 && b < 120 {
        Some(2)
    } else {
        None
    }
}

/// The legend keys inside the slide-point region (x0, y0)-(x1, y1): one bounding box per colour
/// (each colour has exactly one key in that region), sorted by colour index.
fn keys(p: &Presentation, region: [f64; 4]) -> Vec<Key> {
    let img: Image = render_slide(p, 0, &RenderOpts { scale: SCALE, ..Default::default() });
    let px = |v: f64| (v * SCALE).max(0.0) as u32;
    let (x0, y0) = (px(region[0]).min(img.width - 1), px(region[1]).min(img.height - 1));
    let (x1, y1) = (px(region[2]).min(img.width - 1), px(region[3]).min(img.height - 1));
    let mut found: Vec<Option<(u32, u32, u32, u32)>> = vec![None; COLOURS.len()];
    for y in y0..y1 {
        for x in x0..x1 {
            let i = ((y * img.width + x) * 4) as usize;
            if let Some(c) = colour_of(&img.pixels[i..i + 4]) {
                let e = found[c].get_or_insert((x, y, x, y));
                *e = (e.0.min(x), e.1.min(y), e.2.max(x), e.3.max(y));
            }
        }
    }
    found
        .into_iter()
        .enumerate()
        .filter_map(|(colour, b)| {
            b.map(|(l, t, r, bt)| Key {
                colour,
                left: f64::from(l) / SCALE,
                top: f64::from(t) / SCALE,
                right: f64::from(r + 1) / SCALE,
                bottom: f64::from(bt + 1) / SCALE,
            })
        })
        .collect()
}

fn slide_box(f: Frame, b: [f64; 4]) -> [f64; 4] {
    [f.x + b[0] * f.w, f.y + b[1] * f.h, f.x + (b[0] + b[2]) * f.w, f.y + (b[1] + b[3]) * f.h]
}

/// Case 1's search region: the top 28% of the frame (the plot starts at 32%).
fn wide_region() -> [f64; 4] {
    [WIDE.x, WIDE.y, WIDE.x + WIDE.w, WIDE.y + 0.28 * WIDE.h]
}

/// Case 2's search region: the frame right of 74% of its width (the plot ends at 70%).
fn tall_region() -> [f64; 4] {
    [TALL.x + 0.74 * TALL.w, TALL.y, TALL.x + TALL.w, TALL.y + TALL.h]
}

fn inside(k: &Key, b: [f64; 4]) -> bool {
    k.left >= b[0] - 0.5 && k.right <= b[2] + 0.5 && k.top >= b[1] - 0.5 && k.bottom <= b[3] + 0.5
}

#[test]
fn wide_box_draws_one_centred_row() {
    let p = import(&wide_xml(&edge(WIDE_BOX)), WIDE);
    let k = keys(&p, wide_region());
    let b = slide_box(WIDE, WIDE_BOX);
    assert_eq!(k.len(), 2, "expected the 2 legend keys in the top strip, found {k:?}");
    for key in &k {
        assert!(inside(key, b), "key {key:?} outside the manual box {b:?}");
    }
    assert!((k[0].cy() - k[1].cy()).abs() <= 1.0, "keys not in one row: {k:?}");
    // PowerPoint: key centres y 128.75 pt; the box centre is 128.88 pt.
    assert!((k[0].cy() - 128.88).abs() <= 3.0, "row centre y {} vs 128.88", k[0].cy());
    // Series order left to right; PowerPoint's keys start at 278.0 and 373.5 pt (mean 325.75).
    assert_eq!((k[0].colour, k[1].colour), (0, 1), "blue and red keys expected: {k:?}");
    assert!(k[0].left < k[1].left, "series 1 (blue) should come first: {k:?}");
    let mid = (k[0].left + k[1].left) / 2.0;
    assert!((mid - 325.75).abs() <= 6.0, "row is not centred in the box: key lefts mean {mid} vs 325.75");
}

#[test]
fn tall_box_draws_one_centred_column() {
    let p = import(&tall_xml(&edge(TALL_BOX)), TALL);
    let k = keys(&p, tall_region());
    let b = slide_box(TALL, TALL_BOX);
    assert_eq!(k.len(), 3, "expected the 3 legend keys right of the plot, found {k:?}");
    for key in &k {
        assert!(inside(key, b), "key {key:?} outside the manual box {b:?}");
    }
    assert!(k.iter().all(|key| (key.cx() - k[0].cx()).abs() <= 1.0), "keys not in one column: {k:?}");
    assert_eq!(k.iter().map(|key| key.colour).collect::<Vec<_>>(), [0, 1, 2], "blue, red, green keys expected: {k:?}");
    assert!(k[0].cy() < k[1].cy() && k[1].cy() < k[2].cy(), "series order top to bottom: {k:?}");
    // PowerPoint: the entries' text centres average 270.66 pt (box centre 271.16 pt).
    let mean = k.iter().map(Key::cy).sum::<f64>() / 3.0;
    assert!((mean - 270.66).abs() <= 3.0, "column centre y {mean} vs 270.66");
}

#[test]
fn legend_layout_survives_saving_an_edited_chart() {
    let mut p = import(&wide_xml(&edge(WIDE_BOX)), WIDE);
    let before = keys(&p, wide_region());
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
    let mut z = zip::ZipArchive::new(Cursor::new(saved.clone())).expect("zip");
    let mut xml = String::new();
    for i in 0..z.len() {
        let mut e = z.by_index(i).expect("entry");
        if e.name().starts_with("ppt/charts/chart") && e.name().ends_with(".xml") {
            e.read_to_string(&mut xml).expect("read");
        }
    }
    let legend = xml.split("<c:legend>").nth(1).and_then(|s| s.split("</c:legend>").next()).expect("saved c:legend");
    assert!(
        legend.contains("<c:manualLayout>") && legend.contains(r#"<c:xMode val="edge"/>"#) && legend.contains(r#"<c:yMode val="edge"/>"#),
        "saved legend lost its edge manualLayout: {legend}"
    );
    let after = keys(&deckcraft_pptx::import(&saved).expect("import"), wide_region());
    assert_eq!(before.len(), after.len(), "{before:?} vs {after:?}");
    for (a, b) in before.iter().zip(&after) {
        assert!((a.left - b.left).abs() <= 0.5 && (a.top - b.top).abs() <= 0.5, "{before:?} vs {after:?}");
    }
}

/// Guards: without a usable manual box the legend stays at its automatic right-hand place, a
/// column of keys right of the plot (the plot ends at 70% of the frame).
fn assert_automatic(layout: &str) {
    let p = import(&tall_xml(layout), TALL);
    let k = keys(&p, tall_region());
    assert_eq!(k.len(), 3, "automatic right legend keys, found {k:?}");
    assert!(k.iter().all(|key| (key.cx() - k[0].cx()).abs() <= 1.0), "automatic legend should be a column: {k:?}");
}

#[test]
fn automatic_legend_unchanged_without_layout() {
    assert_automatic("<c:layout/>");
}

#[test]
fn zero_width_box_is_ignored() {
    assert_automatic(&edge([TALL_BOX[0], TALL_BOX[1], 0.0, TALL_BOX[3]]));
}
