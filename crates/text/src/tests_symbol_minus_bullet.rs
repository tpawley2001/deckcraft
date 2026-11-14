//! Symbol code 0x2D (`-` or U+F02D) as a bullet is the Adobe Symbol minus sign. When Symbol is not
//! installed it is drawn as PowerPoint draws Symbol's glyph: a long thin bar, not the shorter and
//! thicker minus of whatever face the fallback picks. Measured from PowerPoint's PDF export (18 pt
//! level-2 bullets), in em of the bullet size: left 0.011 right of the bullet's origin, width
//! 0.527, thickness 0.047, bottom 0.233 above the baseline, advance 0.549.
use super::*;
use crate::symbol::{VectorBullet, vector_bullet};

/// One paragraph of `size` pt text with bullet `c` in `font` at `pct`, margin `marl`, indent
/// `indent`, wrapping so the text has at least two lines.
fn lay_bullet(c: &str, font: &str, size: f64, pct: f64, marl: f64, indent: f64) -> TextLayout {
    let text = "Funded by the Helmholtz association and others so the paragraph wraps onto more lines";
    let (p, mut sh) = setup(text, 300.0, 400.0);
    let para = &mut sh.text.as_mut().unwrap().paragraphs[0];
    for r in &mut para.runs {
        r.props.size = Some(size);
    }
    para.end_props.size = Some(size);
    para.props.bullet = Some(Bullet::Char { char: c.into() });
    para.props.bullet_font = Some(font.into());
    para.props.bullet_size = Some(pct);
    para.props.margin_left = Some(marl);
    para.props.indent = Some(indent);
    lay(&p, &sh, 300.0, 400.0)
}

/// The bar decoration, checked against PowerPoint's sizes for an `em` pt bullet.
fn check_bar(l: &TextLayout, em: f64, marl: f64, indent: f64) {
    let bars: Vec<_> = l.decos.iter().filter(|d| d.line == DecoLine::Solid).collect();
    assert_eq!(bars.len(), 1, "expected one bar bullet: {:?}", l.decos);
    let d = bars[0];
    let origin = l.inner.x0 + marl + indent;
    let base = l.lines[0].baseline;
    assert!((d.rect.width() - 0.527 * em).abs() < 0.1, "width {:?}", d.rect);
    assert!((d.rect.height() - 0.047 * em).abs() < 0.02, "thickness {:?}", d.rect);
    assert!((base - d.rect.y1 - 0.233 * em).abs() < 0.02, "bottom {} baseline {base}", d.rect.y1);
    assert!((d.rect.x0 - origin - 0.011 * em).abs() < 0.02, "left {} origin {origin}", d.rect.x0);
    assert!(l.runs.iter().all(|r| r.chars != (0, 0)), "the look-alike glyph is drawn too");
    let label = l.bullet_text.first().and_then(|r| r.label.clone());
    assert_eq!(label.as_deref(), Some("\u{2212}"), "exported text");
}

#[test]
fn symbol_dash_bullet_is_a_long_thin_bar() {
    let l = lay_bullet("-", "Symbol", 18.0, 1.0, 36.0, -18.0);
    check_bar(&l, 18.0, 36.0, -18.0);
    // 0.527 x 18 = 9.49, 0.047 x 18 = 0.85, 0.233 x 18 = 4.19, 0.011 x 18 = 0.20.
    let d = l.decos.iter().find(|d| d.line == DecoLine::Solid).unwrap();
    assert!((d.rect.width() - 9.49).abs() < 0.1 && (d.rect.height() - 0.85).abs() < 0.02, "{:?}", d.rect);
}

#[test]
fn symbol_private_use_dash_is_the_same_bar() {
    check_bar(&lay_bullet("\u{F02D}", "Symbol", 18.0, 1.0, 36.0, -18.0), 18.0, 36.0, -18.0);
}

#[test]
fn bar_scales_with_the_bullet_size() {
    // 75% of 24 pt is an 18 pt bullet; the font name is matched case- and space-insensitively.
    check_bar(&lay_bullet("-", "symbol ", 24.0, 0.75, 36.0, -18.0), 18.0, 36.0, -18.0);
}

#[test]
fn bar_bullet_fits_the_hang_and_text_starts_at_the_margin() {
    let l = lay_bullet("-", "Symbol", 18.0, 1.0, 27.0, -18.0);
    let text_x = l.lines[0].caret_x[0];
    assert!((text_x - (l.inner.x0 + 27.0)).abs() < 0.3, "text at {text_x}");
}

#[test]
fn bar_bullet_advances_symbols_minus_width() {
    // A 9.5 pt hang cannot hold the 0.549 x 18 = 9.88 pt minus: the first line is pushed right.
    let l = lay_bullet("-", "Symbol", 18.0, 1.0, 27.0, -9.5);
    let text_x = l.lines[0].caret_x[0];
    assert!(text_x > l.inner.x0 + 27.0 + 0.2, "text at {text_x}");
}

#[test]
fn other_bullets_are_not_bars() {
    for (c, font) in [("-", "Arial"), ("\u{B7}", "Symbol"), ("-", "Wingdings")] {
        let l = lay_bullet(c, font, 18.0, 1.0, 36.0, -18.0);
        assert!(l.decos.iter().all(|d| d.line != DecoLine::Solid), "{font} {c:?}: {:?}", l.decos);
    }
}

#[test]
fn vector_bullet_maps_symbol_dash_to_a_bar() {
    let bar = VectorBullet::Bar { left: 0.011, width: 0.527, thickness: 0.047, bottom: 0.233 };
    assert_eq!(vector_bullet("-", Some("Symbol")), Some(bar));
    assert_eq!(vector_bullet("\u{F02D}", Some("Symbol")), Some(bar));
    assert_eq!(vector_bullet("-", Some("Arial")), None);
}
