//! Wingdings 0x6F and 0x70 (white squares) are drawn as square rings standing on the baseline, sized as PowerPoint
//! draws them, when Wingdings is not installed. Measured from PowerPoint's PDF export: 0x6F side 0.722 em, frame
//! 0.095 em; 0x70 side 0.722 em, frame 0.143 em; left edge 0.086 em right of the bullet origin (marL + indent).
//! (P02-473)
#![allow(clippy::unwrap_used)]

use super::{Ctx, DecoLine, NoFields, Opts, Rect, Shape, TextLayout, layout};
use deckcraft_model::text::{Bullet, TextBody};
use deckcraft_model::{LayoutType, Presentation, Xfrm, defaults};

const W: f64 = 600.0;
const H: f64 = 300.0;
const MARL: f64 = 27.0;
const INDENT: f64 = -27.0;
const SIZE: f64 = 20.0;
const PCT: f64 = 0.85;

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

/// Checks the ring's side, frame, left edge and bottom against PowerPoint's measurements.
fn check(char: &str, side: f64, frame: f64) {
    let l = lay(char, "Wingdings");
    let em = SIZE * PCT;
    let (d, width) = l
        .decos
        .iter()
        .find_map(|d| if let DecoLine::Frame { width } = d.line { Some((d, width)) } else { None })
        .unwrap_or_else(|| panic!("{char:?}: no square ring: {:?}", l.decos));
    assert!((width - frame * em).abs() < 0.006 * em, "{char:?} frame {width} vs {}", frame * em);
    assert!((d.rect.width() - side * em).abs() < 0.01 * em && (d.rect.height() - side * em).abs() < 0.01 * em, "{char:?} side {:?}", d.rect);
    let origin = l.inner.x0 + MARL + INDENT;
    assert!((d.rect.x0 - origin - 0.086 * em).abs() < 0.02 * em, "{char:?} left {} vs origin {origin}", d.rect.x0);
    assert!((d.rect.y1 - l.lines[0].baseline).abs() < 0.3, "{char:?} bottom {} baseline {}", d.rect.y1, l.lines[0].baseline);
    assert!(l.runs.iter().all(|r| r.chars != (0, 0)), "{char:?}: the look-alike glyph is drawn too");
}

#[test]
fn wingdings_6f_is_a_hollow_square_like_powerpoint() {
    check("o", 0.722, 0.095);
}

#[test]
fn wingdings_private_use_f06f_is_the_same_square() {
    check("\u{f06f}", 0.722, 0.095);
}

#[test]
fn wingdings_70_is_a_heavier_hollow_square() {
    check("p", 0.722, 0.143);
}

#[test]
fn guard_text_still_starts_at_the_margin() {
    let l = lay("o", "Wingdings");
    let text_x = l.lines[0].caret_x[0];
    assert!((text_x - (l.inner.x0 + MARL)).abs() < 0.3, "text at {text_x}");
}
