//! Wingdings 0x6E (a filled square) bullets drawn as PowerPoint draws them when the font isn't
//! installed. Measured from PowerPoint's PDF of a real deck: 32 pt text, 60% bullet (19.2 pt):
//! a filled square 11.0 pt across (0.573 em of the bullet size).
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

fn check_filled(name: &str, ink: &Ink, outer: f64) {
    let (x0, y0, x1, y1) = ink.bullet;
    let (w, h) = (x1 - x0, y1 - y0);
    assert!((w - outer).abs() <= TOL, "{name}: bullet width {w:.2} pt, PowerPoint {outer:.2} pt");
    assert!((h - outer).abs() <= TOL, "{name}: bullet height {h:.2} pt, PowerPoint {outer:.2} pt");
    assert_eq!(ink.mid_runs.len(), 1, "{name}: a filled square has no hole: {:?}", ink.mid_runs);
    let _ = ink.baseline;
}

#[test]
fn wingdings_6e_is_a_filled_square_at_powerpoints_size() {
    // 32 pt x 60% = 19.2 pt bullet: 11.0 pt across (0.573 em).
    check_filled("Wingdings 0x6E", &render(32.0, "Wingdings", "\u{f06e}", 0.6), 11.0);
}

#[test]
fn wingdings_6e_low_byte_code_draws_the_same_square() {
    check_filled("Wingdings U+006E", &render(32.0, "Wingdings", "\u{6e}", 0.6), 11.0);
}

#[test]
fn filled_square_scales_with_the_bullet_size() {
    // 24 pt x 100% = 24 pt bullet.
    check_filled("Wingdings 0x6E at 24 pt", &render(24.0, "Wingdings", "\u{f06e}", 1.0), 0.573 * 24.0);
}
