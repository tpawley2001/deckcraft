//! Wingdings 0x77 (a small black diamond) is drawn as one filled diamond, sized as PowerPoint draws it,
//! when Wingdings is not installed. Measured from PowerPoint's PDF export (28 pt Arial line, 1152 dpi):
//! 0.406 em wide and tall, left edge 0.084 em right of the bullet origin (marL + indent), bottom corner
//! 0.145 em above the baseline. (P02-485)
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

/// The bullet's shape decoration (the only tall decoration on the line).
fn bullet_deco(l: &TextLayout, char: &str) -> Deco {
    let em = SIZE * PCT;
    l.decos.iter().find(|d| d.rect.height() > 0.2 * em).cloned().unwrap_or_else(|| panic!("{char:?}: no diamond decoration: {:?}", l.decos))
}

fn check(char: &str) {
    let l = lay(char, "Wingdings");
    let em = SIZE * PCT;
    let d = bullet_deco(&l, char);
    assert!((d.rect.width() - 0.406 * em).abs() < 0.02 * em, "{char:?} width {} vs {}", d.rect.width(), 0.406 * em);
    assert!((d.rect.height() - 0.406 * em).abs() < 0.02 * em, "{char:?} height {} vs {}", d.rect.height(), 0.406 * em);
    let origin = l.inner.x0 + MARL + INDENT;
    assert!((d.rect.x0 - origin - 0.084 * em).abs() < 0.02 * em, "{char:?} left {} vs origin {origin}", d.rect.x0);
    let base = l.lines[0].baseline;
    assert!((base - d.rect.y1 - 0.145 * em).abs() < 0.02 * em, "{char:?} bottom {} vs baseline {base}", d.rect.y1);
    assert!(l.runs.iter().all(|r| r.chars != (0, 0)), "{char:?}: the look-alike glyph is drawn too");
}

#[test]
fn wingdings_77_is_a_small_diamond_like_powerpoint() {
    check("w");
}

#[test]
fn wingdings_private_use_f077_is_the_same_diamond() {
    check("\u{f077}");
}

#[test]
fn the_diamond_is_well_under_half_the_text_size() {
    let l = lay("w", "Wingdings");
    let d = bullet_deco(&l, "w");
    assert!(d.rect.width() < 0.5 * SIZE, "diamond {} pt wide at {SIZE} pt", d.rect.width());
}

#[test]
fn guard_text_still_starts_at_the_margin() {
    let l = lay("w", "Wingdings");
    let text_x = l.lines[0].caret_x[0];
    assert!((text_x - (l.inner.x0 + MARL)).abs() < 0.3, "text at {text_x}");
}
