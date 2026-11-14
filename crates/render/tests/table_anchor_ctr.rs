//! A table cell with `a:tcPr/@anchorCtr="1"` (ECMA-376 Part 1 §21.1.3.17) draws its text block centred
//! between the cell's left and right margins; without it the text starts at the left margin (7.2 pt).

use deckcraft_color::Rgba;
use deckcraft_model::style::Fill;
use deckcraft_model::text::{Paragraph, TextBody};
use deckcraft_model::{ColorRef, Presentation, Shape, ShapeId, ShapeKind, Table, Xfrm};
use deckcraft_render::{RenderOpts, render_slide};

const SCALE: f64 = 4.0; // px per pt
const X: f64 = 100.0;
const Y: f64 = 100.0;
const W: f64 = 180.0;
const H: f64 = 60.0;

fn deck(anchor_ctr: Option<bool>) -> Presentation {
    let mut t = Table::new(1, 1, W, H);
    let c = t.cell_mut(0, 0).unwrap();
    let mut p = Paragraph::new("Mid");
    p.runs[0].props.size = Some(18.0);
    p.runs[0].props.fill = Some(Fill::solid(ColorRef::rgb(Rgba::rgb(0, 0, 0))));
    c.text = TextBody { paragraphs: vec![p], ..Default::default() };
    c.fill = Some(Fill::None);
    c.anchor_ctr = anchor_ctr;
    let mut p = Presentation::default();
    let shape = Shape { id: ShapeId(2), xfrm: Some(Xfrm::new(X, Y, W, H)), kind: ShapeKind::Table(t), ..Default::default() };
    std::sync::Arc::make_mut(&mut p.slides[0]).shapes = vec![shape];
    p
}

/// Horizontal ink extent (x0, x1) in points of the dark pixels inside the cell.
fn ink(p: &Presentation) -> (f64, f64) {
    let img = render_slide(p, 0, &RenderOpts { scale: SCALE, ..Default::default() });
    let px = |pt: f64| (pt * SCALE).round() as u32;
    let (mut x0, mut x1) = (u32::MAX, 0);
    for y in px(Y + 1.0)..px(Y + H - 1.0) {
        for x in px(X + 1.0)..px(X + W - 1.0) {
            let c = img.pixel(x, y);
            if c[3] > 0 && u32::from(c[0]) + u32::from(c[1]) + u32::from(c[2]) < 200 {
                x0 = x0.min(x);
                x1 = x1.max(x);
            }
        }
    }
    assert!(x1 >= x0, "no text ink in the cell");
    (f64::from(x0) / SCALE, f64::from(x1 + 1) / SCALE)
}

#[test]
fn anchor_ctr_centres_a_single_line_in_the_cell() {
    let (x0, x1) = ink(&deck(Some(true)));
    let mid = X + W / 2.0;
    assert!(((x0 + x1) / 2.0 - mid).abs() < 1.0, "ink {x0}-{x1}, cell centre {mid}");
}

#[test]
fn without_anchor_ctr_text_starts_at_the_left_margin() {
    for flag in [None, Some(false)] {
        let (x0, _) = ink(&deck(flag));
        assert!(x0 > X + 7.2 && x0 < X + 10.0, "{flag:?}: ink starts at {x0}");
    }
}
