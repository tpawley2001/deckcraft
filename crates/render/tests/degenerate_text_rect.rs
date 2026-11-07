//! A preset whose text rectangle collapses to no width (`frame` with adj1 = 50000 on a square shape:
//! l = r = the centre, ECMA-376 Part 1 §20.1.9.22) draws its text on one line, centred, as PowerPoint
//! does. Measured from PowerPoint's PDF of a 72 x 72 pt frame with "Frame" at 14 pt, centred both ways:
//! ink 36.6 pt wide x 9.4 pt tall, centred on the shape within 0.2 pt.

use deckcraft_color::Rgba;
use deckcraft_model::style::{Fill, Line};
use deckcraft_model::text::{Align, Anchor, Paragraph, TextBody};
use deckcraft_model::{ColorRef, Geom, Presentation, Shape, ShapeId, Xfrm};
use deckcraft_render::{RenderOpts, render_slide};

const SCALE: f64 = 8.0; // px per pt
const BOX_X: f64 = 100.0;
const BOX_Y: f64 = 100.0;
const SIDE: f64 = 72.0;

/// Ink box (x0, y0, x1, y1) in points of black text in a `frame` shape with the given adjust value.
fn text_ink(text: &str, adj1: Option<f64>) -> (f64, f64, f64, f64) {
    let mut p = Presentation::default();
    let mut para = Paragraph::new(text);
    para.runs[0].props.size = Some(14.0);
    para.runs[0].props.fill = Some(Fill::solid(ColorRef::rgb(Rgba::rgb(0, 0, 0))));
    para.props.align = Some(Align::Center);
    let mut body = TextBody { paragraphs: vec![para], ..Default::default() };
    body.body.anchor = Some(Anchor::Middle);
    let shape = Shape {
        id: ShapeId(2),
        xfrm: Some(Xfrm::new(BOX_X, BOX_Y, SIDE, SIDE)),
        geom: Geom::Preset { name: "frame".into(), adj: adj1.into_iter().collect() },
        fill: Some(Fill::None),
        line: Some(Line { fill: Some(Fill::None), ..Default::default() }),
        text: Some(body),
        ..Default::default()
    };
    std::sync::Arc::make_mut(&mut p.slides[0]).shapes = vec![shape];
    let img = render_slide(&p, 0, &RenderOpts { scale: SCALE, ..Default::default() });
    let dark = |x: u32, y: u32| {
        let c = img.pixel(x, y);
        c[3] > 0 && u32::from(c[0]) + u32::from(c[1]) + u32::from(c[2]) < 384
    };
    // Search well beyond the shape: wrapped letters may spill out of it.
    let px = |pt: f64| (pt * SCALE).round() as u32;
    let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0, 0);
    for y in px(BOX_Y - 60.0)..px(BOX_Y + SIDE + 60.0) {
        for x in px(BOX_X - 60.0)..px(BOX_X + SIDE + 60.0) {
            if dark(x, y) {
                x0 = x0.min(x);
                x1 = x1.max(x);
                y0 = y0.min(y);
                y1 = y1.max(y);
            }
        }
    }
    assert!(x1 >= x0, "{text:?}: no text ink drawn");
    let pt = |v: u32| f64::from(v) / SCALE;
    (pt(x0), pt(y0), pt(x1 + 1), pt(y1 + 1))
}

#[test]
fn frame_full_width_adjust_draws_one_centred_line() {
    let (x0, y0, x1, y1) = text_ink("Frame", Some(50000.0));
    let (w, h) = (x1 - x0, y1 - y0);
    assert!(h <= 13.0, "ink {w:.1} x {h:.1} pt: PowerPoint draws one line 9.4 pt tall, not a letter per line");
    assert!(w >= 25.0, "ink {w:.1} pt wide: PowerPoint draws the word on one line (36.6 pt)");
    let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let (sx, sy) = (BOX_X + SIDE / 2.0, BOX_Y + SIDE / 2.0);
    assert!((cx - sx).abs() <= 2.0, "ink centre x {cx:.1}, shape centre {sx:.1}");
    assert!((cy - sy).abs() <= 2.0, "ink centre y {cy:.1}, shape centre {sy:.1}");
}

#[test]
fn ordinary_frame_still_wraps() {
    // Default adjust (12.5%): text rect 9..63 pt, minus 7.2 pt insets = 39.6 pt to wrap in.
    let (x0, y0, x1, y1) = text_ink("Frame frame frame", None);
    assert!(y1 - y0 > 20.0, "three words in a 39.6 pt column wrap onto several lines ({:.1} pt tall)", y1 - y0);
    assert!(x0 >= BOX_X + 9.0 + 7.2 - 1.0 && x1 <= BOX_X + 63.0 - 7.2 + 1.0, "ink {x0:.1}..{x1:.1} stays in the text rect");
}
