//! Wingdings 0x76 (the four-diamond ornament, U+2756) bullets drawn as PowerPoint draws them when
//! the font isn't installed. Measured from PowerPoint's PDF of a real deck: 36 pt text, 75% bullet
//! (27 pt): ink box starts 0.088 em right of the bullet origin, 0.718 em wide, 0.722 em tall, its
//! bottom on the baseline.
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

fn check_quad(name: &str, ink: &Ink, s: f64) {
    let (x0, y0, x1, y1) = ink.bullet;
    let (w, h) = (x1 - x0, y1 - y0);
    let left = BOX_X + INSET + 0.088 * s;
    assert!((x0 - left).abs() <= TOL, "{name}: bullet ink left {x0:.2} pt, PowerPoint {left:.2} pt");
    assert!((w - 0.718 * s).abs() <= TOL, "{name}: bullet width {w:.2} pt, PowerPoint {:.2} pt", 0.718 * s);
    assert!((h - 0.722 * s).abs() <= TOL, "{name}: bullet height {h:.2} pt, PowerPoint {:.2} pt", 0.722 * s);
    assert!((y1 - ink.baseline).abs() <= TOL, "{name}: bullet bottom {y1:.2} pt, baseline {:.2} pt", ink.baseline);
    let _ = &ink.mid_runs;
}

#[test]
fn wingdings_76_private_use_at_36pt_75_percent() {
    check_quad("Wingdings U+F076 36pt x 75%", &render(36.0, "Wingdings", "\u{f076}", 0.75), 27.0);
}

#[test]
fn wingdings_76_low_byte_at_36pt_75_percent() {
    check_quad("Wingdings v 36pt x 75%", &render(36.0, "Wingdings", "v", 0.75), 27.0);
}

#[test]
fn wingdings_76_scales_with_the_bullet_size() {
    check_quad("Wingdings U+F076 24pt x 100%", &render(24.0, "Wingdings", "\u{f076}", 1.0), 24.0);
}
