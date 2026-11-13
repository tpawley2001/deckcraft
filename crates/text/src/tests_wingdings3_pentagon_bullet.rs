//! Wingdings 3 code 0xB4 (U+00B4 or U+F0B4) is drawn as PowerPoint draws Wingdings 3's glyph when the font is
//! not installed: a solid pentagon arrow pointing right (a rectangle ending in a point), not a triangle.
//! Measured from PowerPoint's PDF export (corpus deck 013b9718bc slide 19, 28 pt bullets), in em of the bullet
//! size: ink left 0.082 right of the bullet origin (marL + indent), width 0.705, height 0.375, bottom 0.170
//! above the baseline. (P02-491)
#![allow(clippy::unwrap_used)]

use super::{Ctx, DecoLine, NoFields, Opts, Rect, Shape, TextLayout, layout};
use deckcraft_model::text::{Bullet, TextBody};
use deckcraft_model::{LayoutType, Presentation, Xfrm, defaults};

const W: f64 = 600.0;
const H: f64 = 300.0;
const MARL: f64 = 27.0;
const INDENT: f64 = -27.0;
const SIZE: f64 = 28.0;
const PCT: f64 = 1.0;

fn lay(char: &str, font: &str) -> TextLayout {
    let mut p = Presentation::default();
    let kind = defaults::layout_of_kind(&p, LayoutType::TitleAndContent).unwrap();
    let mut s = defaults::new_slide(&mut p, kind).expect("slide");
    let mut body = s.shapes.remove(1);
    body.xfrm = Some(Xfrm::new(0.0, 0.0, W, H));
    let mut t = TextBody::from_text("Project Team");
    t.body.autofit = None;
    t.body.wrap = Some(true);
    (t.body.inset_l, t.body.inset_t, t.body.inset_r, t.body.inset_b) = (Some(7.2), Some(3.6), Some(7.2), Some(3.6));
    for para in &mut t.paragraphs {
        para.props.bullet = Some(Bullet::Char { char: char.into() });
        para.props.bullet_font = Some(font.into());
        para.props.bullet_size = Some(PCT);
        para.props.margin_left = Some(MARL);
        para.props.indent = Some(INDENT);
        para.end_props.size = Some(SIZE);
        for r in &mut para.runs {
            r.props.size = Some(SIZE);
        }
    }
    body.text = Some(t);
    s.shapes = vec![body.clone()];
    p.slides = vec![std::sync::Arc::new(s)];
    let sh: Shape = body;
    let ctx = Ctx::for_slide(&p, &p.slides[0]).unwrap();
    layout(&ctx, &sh, sh.text.as_ref().unwrap(), &Opts { rect: Rect::new(0.0, 0.0, W, H), fields: &NoFields, prompt_color: None, no_shrink: false })
}

/// Checks the one decoration's box against PowerPoint's measurements.
fn check(char: &str) {
    let l = lay(char, "Wingdings 3");
    let em = SIZE * PCT;
    assert_eq!(l.decos.len(), 1, "{char:?}: expected one shape bullet: {:?}", l.decos);
    let d = &l.decos[0];
    assert!(!matches!(d.line, DecoLine::Triangle { .. }), "{char:?}: still a triangle");
    let origin = l.inner.x0 + MARL + INDENT;
    let base = l.lines[0].baseline;
    assert!((d.rect.x0 - origin - 0.082 * em).abs() < 0.02 * em, "{char:?} left {} vs origin {origin}", d.rect.x0);
    assert!((d.rect.width() - 0.705 * em).abs() < 0.02 * em, "{char:?} width {:?}", d.rect);
    assert!((d.rect.height() - 0.375 * em).abs() < 0.02 * em, "{char:?} height {:?}", d.rect);
    assert!((base - d.rect.y1 - 0.170 * em).abs() < 0.02 * em, "{char:?} bottom {} baseline {base}", d.rect.y1);
    assert!(l.runs.iter().all(|r| r.chars != (0, 0)), "{char:?}: the look-alike glyph is drawn too");
}

#[test]
fn wingdings3_b4_is_a_flat_pentagon_arrow_like_powerpoint() {
    check("\u{b4}");
}

#[test]
fn wingdings3_private_use_f0b4_is_the_same_arrow() {
    check("\u{f0b4}");
}

#[test]
fn guard_wingdings3_7d_stays_a_triangle() {
    let l = lay("}", "Wingdings 3");
    assert!(l.decos.iter().any(|d| matches!(d.line, DecoLine::Triangle { right: true })), "{:?}", l.decos);
}

#[test]
fn guard_text_still_starts_at_the_margin() {
    let l = lay("\u{b4}", "Wingdings 3");
    let text_x = l.lines[0].caret_x[0];
    assert!((text_x - (l.inner.x0 + MARL)).abs() < 0.3, "text at {text_x}");
}
