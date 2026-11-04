//! Wingdings 3 arrow bullets (`buFont typeface="Wingdings 3"`, `buChar` 0x7D / 0x7C) are drawn as
//! PowerPoint draws them when the font isn't installed: a tall, narrow triangle about 0.8 em high
//! and 0.4 em wide of the bullet size. Measured from PowerPoint's PDF of a 24 pt, 68% bullet:
//! ink 13.0 pt tall x 6.5 pt wide.

use deckcraft_color::Rgba;
use deckcraft_model::style::{Fill, Line};
use deckcraft_model::text::{Bullet, Paragraph, TextBody};
use deckcraft_model::{ColorRef, Presentation, Shape, ShapeId, Xfrm};
use deckcraft_render::{RenderOpts, render_slide};

const SCALE: f64 = 8.0; // px per pt
const BOX_X: f64 = 50.0;
const BOX_Y: f64 = 50.0;
const INSET: f64 = 7.2;

/// Ink box (x0, y0, x1, y1) in points of the bullet, plus per-column ink heights in points,
/// for a 24 pt paragraph whose bullet is `ch` in Wingdings 3 at 68%, with a 36 pt hanging indent.
fn bullet_ink(ch: &str) -> Option<((f64, f64, f64, f64), Vec<f64>)> {
    let mut p = Presentation::default();
    let mut para = Paragraph::new("Text");
    para.runs[0].props.size = Some(24.0);
    para.runs[0].props.fill = Some(Fill::solid(ColorRef::rgb(Rgba::rgb(0, 0, 0))));
    para.props.bullet = Some(Bullet::Char { char: ch.into() });
    para.props.bullet_font = Some("Wingdings 3".into());
    para.props.bullet_size = Some(0.68);
    para.props.bullet_color = Some(ColorRef::rgb(Rgba::rgb(0, 0, 0)));
    para.props.margin_left = Some(36.0);
    para.props.indent = Some(-36.0);
    let mut body = TextBody { paragraphs: vec![para], ..Default::default() };
    body.body.inset_l = Some(INSET);
    body.body.inset_t = Some(INSET);
    let shape = Shape {
        id: ShapeId(2),
        xfrm: Some(Xfrm::new(BOX_X, BOX_Y, 400.0, 100.0)),
        fill: Some(Fill::None),
        line: Some(Line { fill: Some(Fill::None), ..Default::default() }),
        text: Some(body),
        ..Default::default()
    };
    std::sync::Arc::make_mut(&mut p.slides[0]).shapes = vec![shape];
    let img = render_slide(&p, 0, &RenderOpts { scale: SCALE, ..Default::default() });
    // The bullet sits between the inset edge and the text start (36 pt in).
    let px = |pt: f64| (pt * SCALE).round() as u32;
    let (cx0, cx1) = (px(BOX_X + INSET - 1.0), px(BOX_X + INSET + 30.0));
    let (cy0, cy1) = (px(BOX_Y), px(BOX_Y + 60.0));
    let dark = |x: u32, y: u32| {
        let c = img.pixel(x, y);
        c[3] > 0 && u32::from(c[0]) + u32::from(c[1]) + u32::from(c[2]) < 384
    };
    let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0, 0);
    let mut cols = Vec::new();
    for x in cx0..cx1 {
        let n = (cy0..cy1).filter(|&y| dark(x, y)).count();
        if n > 0 {
            x0 = x0.min(x);
            x1 = x1.max(x);
            for y in cy0..cy1 {
                if dark(x, y) {
                    y0 = y0.min(y);
                    y1 = y1.max(y);
                }
            }
        }
        cols.push(n as f64 / SCALE);
    }
    if x1 < x0 {
        return None;
    }
    let pt = |v: u32| f64::from(v) / SCALE;
    let cols = cols[(x0 - cx0) as usize..=(x1 - cx0) as usize].to_vec();
    Some(((pt(x0), pt(y0), pt(x1 + 1), pt(y1 + 1)), cols))
}

fn check_size(ch: &str) -> Vec<f64> {
    let ((x0, y0, x1, y1), cols) = bullet_ink(ch).unwrap_or_else(|| panic!("{ch:?}: no bullet ink drawn"));
    let (w, h) = (x1 - x0, y1 - y0);
    assert!((h - 13.0).abs() <= 1.2, "{ch:?}: bullet ink height {h:.2} pt, PowerPoint 13.0 pt");
    assert!((w - 6.5).abs() <= 1.2, "{ch:?}: bullet ink width {w:.2} pt, PowerPoint 6.5 pt");
    cols
}

#[test]
fn right_triangle_bullet_is_tall_and_narrow() {
    let cols = check_size("}");
    let n = cols.len();
    let (first, last) = (cols[..n.div_ceil(5)].iter().cloned().fold(0.0, f64::max), cols[n - n.div_ceil(5)..].iter().cloned().fold(0.0, f64::max));
    assert!(first > 10.0, "flat left edge: tallest left column {first:.2} pt");
    assert!(last < 6.0, "apex on the right: tallest right column {last:.2} pt");
}

#[test]
fn private_use_code_draws_the_same_triangle() {
    check_size("\u{f07d}");
}

#[test]
fn left_triangle_bullet_is_the_mirror() {
    let cols = check_size("|");
    let n = cols.len();
    let (first, last) = (cols[..n.div_ceil(5)].iter().cloned().fold(0.0, f64::max), cols[n - n.div_ceil(5)..].iter().cloned().fold(0.0, f64::max));
    assert!(first < 6.0, "apex on the left: tallest left column {first:.2} pt");
    assert!(last > 10.0, "flat right edge: tallest right column {last:.2} pt");
}
