//! Wingdings 0xD8 (the 3-D arrowhead bullet) is drawn as PowerPoint draws it when Wingdings is not
//! installed. Measured from PowerPoint's PDF export (28 pt bullet in a 28 pt Arial line, 600 dpi): the
//! ink spans 0.084..0.705 em right of the bullet origin (marL + indent) and 0.000..0.720 em above the
//! baseline, its tip 0.360 em up; the look-alike glyph (U+27A2) we drew was ~27% wider. (P02-597)
#![allow(clippy::unwrap_used)]

use super::{Ctx, Deco, NoFields, Opts, Rect, Shape, TextLayout, layout};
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
    let mut t = TextBody::from_text("Computer memory defines state");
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

/// The union of the bullet's tall decorations (the arrowhead may be drawn as more than one).
fn bullet_box(l: &TextLayout, char: &str) -> Rect {
    let em = SIZE * PCT;
    let mut it = l.decos.iter().filter(|d| d.rect.height() > 0.2 * em).map(|d: &Deco| d.rect);
    let first = it.next().unwrap_or_else(|| panic!("{char:?}: no arrowhead decoration: {:?}", l.decos));
    it.fold(first, |a, b| a.union(b))
}

fn check(char: &str) {
    let l = lay(char, "Wingdings");
    let em = SIZE * PCT;
    let b = bullet_box(&l, char);
    let origin = l.inner.x0 + MARL + INDENT;
    let base = l.lines[0].baseline;
    let tol = 0.02 * em;
    assert!((b.x0 - origin - 0.084 * em).abs() < tol, "{char:?} left {} vs {}", b.x0 - origin, 0.084 * em);
    assert!((b.x1 - origin - 0.705 * em).abs() < tol, "{char:?} right {} vs {}", b.x1 - origin, 0.705 * em);
    assert!((base - b.y0 - 0.720 * em).abs() < tol, "{char:?} top {} above baseline vs {}", base - b.y0, 0.720 * em);
    assert!((base - b.y1).abs() < tol, "{char:?} bottom {} above baseline vs 0", base - b.y1);
    assert!(l.runs.iter().all(|r| r.chars != (0, 0)), "{char:?}: the look-alike glyph is drawn too");
}

#[test]
fn wingdings_d8_is_powerpoints_arrowhead() {
    check("\u{d8}");
}

#[test]
fn wingdings_private_use_f0d8_is_the_same_arrowhead() {
    check("\u{f0d8}");
}

#[test]
fn guard_text_still_starts_at_the_margin() {
    let l = lay("\u{d8}", "Wingdings");
    let text_x = l.lines[0].caret_x[0];
    assert!((text_x - (l.inner.x0 + MARL)).abs() < 0.3, "text at {text_x}");
}

#[test]
fn guard_wingdings_2_d8_is_not_this_arrowhead() {
    let l = lay("\u{d8}", "Wingdings 2");
    let em = SIZE * PCT;
    let boxes = l.decos.iter().filter(|d| d.rect.height() > 0.2 * em).count();
    assert_eq!(boxes, 0, "Wingdings 2 0xD8 is another glyph: {:?}", l.decos);
}
