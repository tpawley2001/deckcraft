//! Webdings code 0x34 (U+0034 or U+F034) is drawn as PowerPoint draws Webdings' glyph when the font is not
//! installed: a small filled right-pointing triangle standing on the baseline, not the large look-alike `▶`.
//! Measured from PowerPoint's PDF export (corpus deck 5f0fb9a3a0 slide 6, Arial 22 pt, bullet 80%), in em of
//! the bullet size: ink left 0.371 right of the bullet origin (marL + indent), width 0.312, height 0.617,
//! bottom 0.012 above the baseline; advance 1.000 em (Webdings' own width).
#![allow(clippy::unwrap_used)]

use super::{Ctx, Deco, DecoLine, NoFields, Opts, Rect, Shape, TextLayout, layout, webdings_advance, wingdings_advance};
use deckcraft_model::text::{Bullet, TextBody};
use deckcraft_model::{LayoutType, Presentation, Xfrm, defaults};

const W: f64 = 600.0;
const H: f64 = 300.0;
const INSET: f64 = 7.2;

fn lay(char: &str, font: &str, size: f64, pct: f64, marl: f64, indent: f64) -> TextLayout {
    let mut p = Presentation::default();
    let kind = defaults::layout_of_kind(&p, LayoutType::TitleAndContent).unwrap();
    let mut s = defaults::new_slide(&mut p, kind).expect("slide");
    let mut body = s.shapes.remove(1);
    body.xfrm = Some(Xfrm::new(0.0, 0.0, W, H));
    let mut t = TextBody::from_text("Project Team");
    t.body.autofit = None;
    t.body.wrap = Some(true);
    (t.body.inset_l, t.body.inset_t, t.body.inset_r, t.body.inset_b) = (Some(INSET), Some(3.6), Some(INSET), Some(3.6));
    for para in &mut t.paragraphs {
        para.props.bullet = Some(Bullet::Char { char: char.into() });
        para.props.bullet_font = Some(font.into());
        para.props.bullet_size = Some(pct);
        para.props.margin_left = Some(marl);
        para.props.indent = Some(indent);
        para.end_props.size = Some(size);
        for r in &mut para.runs {
            r.props.size = Some(size);
        }
    }
    body.text = Some(t);
    s.shapes = vec![body.clone()];
    p.slides = vec![std::sync::Arc::new(s)];
    let sh: Shape = body;
    let ctx = Ctx::for_slide(&p, &p.slides[0]).unwrap();
    layout(&ctx, &sh, sh.text.as_ref().unwrap(), &Opts { rect: Rect::new(0.0, 0.0, W, H), fields: &NoFields, prompt_color: None, no_shrink: false })
}

fn one_deco(l: &TextLayout) -> &Deco {
    assert_eq!(l.decos.len(), 1, "expected one shape bullet: {:?}", l.decos);
    &l.decos[0]
}

/// Checks the triangle's box against PowerPoint's measurements (hanging bullet, marL 27 / indent −27).
fn check(char: &str, font: &str, size: f64, pct: f64) {
    let l = lay(char, font, size, pct, 27.0, -27.0);
    let em = size * pct;
    let d = one_deco(&l);
    assert!(matches!(d.line, DecoLine::Triangle { right: true }), "{char:?}: not a right triangle: {:?}", d.line);
    let origin = l.inner.x0;
    let base = l.lines[0].baseline;
    assert!((d.rect.x0 - origin - 0.371 * em).abs() < 0.02 * em, "{char:?} left {} vs origin {origin}", d.rect.x0);
    assert!((d.rect.width() - 0.312 * em).abs() < 0.02 * em, "{char:?} width {:?}", d.rect);
    assert!((d.rect.height() - 0.617 * em).abs() < 0.02 * em, "{char:?} height {:?}", d.rect);
    assert!((base - d.rect.y1 - 0.012 * em).abs() < 0.02 * em, "{char:?} bottom {} baseline {base}", d.rect.y1);
    assert!(l.runs.iter().all(|r| r.chars != (0, 0)), "{char:?}: the look-alike glyph is drawn too");
}

/// The text start when the text follows the bullet directly (marL 0, indent 0).
fn text_start(char: &str, font: &str, size: f64, pct: f64) -> f64 {
    let l = lay(char, font, size, pct, 0.0, 0.0);
    l.lines[0].caret_x[0] - l.inner.x0
}

#[test]
fn webdings_f034_is_a_small_right_triangle_like_powerpoint() {
    check("\u{f034}", "Webdings", 22.0, 0.8);
}

#[test]
fn webdings_plain_34_is_the_same_triangle() {
    check("4", "Webdings", 22.0, 0.8);
}

#[test]
fn webdings_font_name_is_trimmed_and_case_insensitive() {
    check("\u{f034}", " webdings ", 28.0, 1.0);
    let l = lay("\u{f034}", " webdings ", 28.0, 1.0, 27.0, -27.0);
    let d = one_deco(&l);
    let base = l.lines[0].baseline;
    assert!((d.rect.x0 - l.inner.x0 - 10.39).abs() < 0.56, "left {:?}", d.rect);
    assert!((d.rect.x1 - l.inner.x0 - 19.13).abs() < 0.56, "right {:?}", d.rect);
    assert!((d.rect.height() - 17.28).abs() < 0.56, "height {:?}", d.rect);
    assert!((base - d.rect.y1 - 0.34).abs() < 0.56, "bottom {} baseline {base}", d.rect.y1);
    assert!((text_start("\u{f034}", " webdings ", 28.0, 1.0) - 28.0).abs() < 0.05);
}

#[test]
fn webdings_triangle_box_ratio() {
    let l = lay("\u{f034}", "Webdings", 28.0, 1.0, 27.0, -27.0);
    let d = one_deco(&l);
    assert!(matches!(d.line, DecoLine::Triangle { right: true }), "{:?}", d.line);
    assert!((d.rect.width() / d.rect.height() - 0.506).abs() < 0.01, "{:?}", d.rect);
}

#[test]
fn webdings_bullet_advance_is_one_em() {
    for c in ["\u{f034}", "4"] {
        let x = text_start(c, "Webdings", 22.0, 0.8);
        assert!((x - 17.6).abs() < 0.05, "{c:?}: text starts {x} pt after the bullet origin");
    }
    assert_eq!(webdings_advance(Some("Webdings"), "\u{f034}"), Some(1.0));
    assert_eq!(webdings_advance(Some("Webdings"), "\u{f033}"), None);
    assert_eq!(webdings_advance(Some("Wingdings"), "\u{f034}"), None);
}

#[test]
fn guard_webdings_f033_is_unchanged() {
    let l = lay("\u{f033}", "Webdings", 28.0, 1.0, 27.0, -27.0);
    assert!(l.decos.is_empty(), "{:?}", l.decos);
}

#[test]
fn guard_wingdings_34_is_not_this_triangle() {
    let l = lay("\u{f034}", "Wingdings", 28.0, 1.0, 27.0, -27.0);
    assert!(!l.decos.iter().any(|d| matches!(d.line, DecoLine::Triangle { .. })), "{:?}", l.decos);
}

#[test]
fn guard_wingdings3_7d_keeps_its_triangle() {
    let l = lay("\u{f07d}", "Wingdings 3", 28.0, 1.0, 27.0, -27.0);
    let d = one_deco(&l);
    assert!(matches!(d.line, DecoLine::Triangle { right: true }), "{:?}", d.line);
    assert!((d.rect.height() - 0.80 * 28.0).abs() < 0.05 && (d.rect.width() - 0.40 * 28.0).abs() < 0.05, "{:?}", d.rect);
}

#[test]
fn guard_wingdings_d8_advance_unchanged() {
    assert_eq!(wingdings_advance(Some("Wingdings"), "\u{F0D8}"), Some(0.794));
}
