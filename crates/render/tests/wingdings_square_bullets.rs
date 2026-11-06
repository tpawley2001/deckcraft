//! Square symbol-font bullets drawn as PowerPoint draws them when the font isn't installed.
//! Measured from PowerPoint's PDF of a real deck (4 px per pt):
//! - Wingdings 0xA8 at 29 pt text, 60% bullet (17.4 pt): a hollow square 12.5 pt across with a
//!   1.25 pt stroke, its bottom edge on the baseline.
//! - Wingdings 2 0xA4 at 26 pt text, 70% bullet (18.2 pt): a square ring 13.25 pt across, a
//!   3.5 pt frame round a 6.25 pt hole, its bottom edge on the baseline.

use deckcraft_color::Rgba;
use deckcraft_model::style::{Fill, Line};
use deckcraft_model::text::{Bullet, Paragraph, TextBody};
use deckcraft_model::{ColorRef, Presentation, Shape, ShapeId, Xfrm};
use deckcraft_render::{RenderOpts, render_slide};

const SCALE: f64 = 8.0; // px per pt
const BOX_X: f64 = 50.0;
const BOX_Y: f64 = 50.0;
const INSET: f64 = 7.2;
const TOL: f64 = 0.75;

struct Ink {
    /// Bullet ink box (x0, y0, x1, y1) in points.
    bullet: (f64, f64, f64, f64),
    /// Red runs (start, end) in points along the bullet's middle row.
    mid_runs: Vec<(f64, f64)>,
    /// Bottom of the text's "H" ink: the baseline.
    baseline: f64,
}

fn render(text_size: f64, font: &str, ch: &str, bullet_size: f64) -> Ink {
    let mut p = Presentation::default();
    let mut para = Paragraph::new("HHH");
    para.runs[0].props.size = Some(text_size);
    para.runs[0].props.fill = Some(Fill::solid(ColorRef::rgb(Rgba::rgb(0, 0, 0))));
    para.props.bullet = Some(Bullet::Char { char: ch.into() });
    para.props.bullet_font = Some(font.into());
    para.props.bullet_size = Some(bullet_size);
    para.props.bullet_color = Some(ColorRef::rgb(Rgba::rgb(255, 0, 0)));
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
    let px = |pt: f64| (pt * SCALE).round() as u32;
    let pt = |v: u32| f64::from(v) / SCALE;
    // More than half covered: red over white keeps green below 128, black text keeps all three.
    let red = |x: u32, y: u32| {
        let c = img.pixel(x, y);
        c[3] > 0 && c[0] >= 128 && c[1] < 128 && c[2] < 128
    };
    let black = |x: u32, y: u32| {
        let c = img.pixel(x, y);
        c[3] > 0 && c[0] < 128 && c[1] < 128 && c[2] < 128
    };
    let (y0, y1) = (px(BOX_Y), px(BOX_Y + 80.0));
    let bbox = |x0: u32, x1: u32, f: &dyn Fn(u32, u32) -> bool| {
        let (mut a, mut b, mut c, mut d) = (u32::MAX, u32::MAX, 0, 0);
        for y in y0..y1 {
            for x in x0..x1 {
                if f(x, y) {
                    a = a.min(x);
                    b = b.min(y);
                    c = c.max(x);
                    d = d.max(y);
                }
            }
        }
        assert!(c >= a, "no ink found");
        (a, b, c, d)
    };
    // The bullet hangs between the inset edge and the text start, 36 pt in.
    let (bx0, by0, bx1, by1) = bbox(px(BOX_X + INSET - 2.0), px(BOX_X + INSET + 34.0), &red);
    let (_, _, _, ty1) = bbox(px(BOX_X + INSET + 34.0), px(BOX_X + INSET + 80.0), &black);
    let mid = (by0 + by1) / 2;
    let mut runs: Vec<(u32, u32)> = vec![];
    for x in bx0..=bx1 {
        if red(x, mid) {
            match runs.last_mut() {
                Some(r) if r.1 + 1 == x => r.1 = x,
                _ => runs.push((x, x)),
            }
        }
    }
    Ink {
        bullet: (pt(bx0), pt(by0), pt(bx1 + 1), pt(by1 + 1)),
        mid_runs: runs.into_iter().map(|(a, b)| (pt(a), pt(b + 1))).collect(),
        baseline: pt(ty1 + 1),
    }
}

/// Checks a square frame: outer size, frame thickness on the middle row, an empty hole between,
/// and the bottom edge on the baseline.
fn check(name: &str, ink: &Ink, outer: f64, frame: f64, frame_tol: f64) {
    let (x0, y0, x1, y1) = ink.bullet;
    let (w, h) = (x1 - x0, y1 - y0);
    assert!((w - outer).abs() <= TOL, "{name}: bullet width {w:.2} pt, PowerPoint {outer:.2} pt");
    assert!((h - outer).abs() <= TOL, "{name}: bullet height {h:.2} pt, PowerPoint {outer:.2} pt");
    assert_eq!(ink.mid_runs.len(), 2, "{name}: the middle row should cross the frame twice (a hole between): {:?}", ink.mid_runs);
    for (a, b) in &ink.mid_runs {
        let t = b - a;
        assert!((t - frame).abs() <= frame_tol, "{name}: frame {t:.2} pt thick, PowerPoint {frame:.2} pt");
    }
    let hole = ink.mid_runs[1].0 - ink.mid_runs[0].1;
    let want_hole = outer - 2.0 * frame;
    assert!((hole - want_hole).abs() <= TOL, "{name}: hole {hole:.2} pt, PowerPoint {want_hole:.2} pt");
    assert!((y1 - ink.baseline).abs() <= 0.6, "{name}: bullet bottom {y1:.2} pt, baseline {:.2} pt", ink.baseline);
}

#[test]
fn wingdings_a8_is_a_hollow_square_on_the_baseline() {
    // 29 pt x 60% = 17.4 pt bullet: 12.5 pt across (0.718 em), 1.25 pt stroke (0.072 em).
    check("Wingdings 0xA8", &render(29.0, "Wingdings", "\u{f0a8}", 0.6), 12.5, 1.25, 0.5);
}

#[test]
fn wingdings_a8_low_byte_code_draws_the_same_square() {
    check("Wingdings U+00A8", &render(29.0, "Wingdings", "\u{a8}", 0.6), 12.5, 1.25, 0.5);
}

#[test]
fn wingdings_2_a4_is_a_square_ring_on_the_baseline() {
    // 26 pt x 70% = 18.2 pt bullet: 13.25 pt across (0.728 em), 3.5 pt frame (0.192 em).
    check("Wingdings 2 0xA4", &render(26.0, "Wingdings 2", "\u{f0a4}", 0.7), 13.25, 3.5, 0.6);
}

#[test]
fn square_scales_with_the_bullet_size() {
    // Same geometry in em at a different size: 20 pt x 100% = 20 pt bullet.
    check("Wingdings 2 0xA4 at 20 pt", &render(20.0, "Wingdings 2", "\u{f0a4}", 1.0), 0.728 * 20.0, 0.192 * 20.0, 0.6);
}
