//! A bullet wider than its hanging indent pushes the first line's text to the bullet's origin
//! plus its advance, with no extra gap. Measured from PowerPoint's PDF export: a 24pt Wingdings
//! 0x76 bullet (0.891 em = 21.384pt) in a 13.625pt hang puts the text 21.38pt after the bullet's
//! origin; a 28pt Arial U+2022 bullet in a 0.625pt hang puts it 9.79pt (the bullet's advance) after.
use super::*;

/// A wrapping 24pt paragraph with Wingdings bullet `c` at `pct` of the text size, margin
/// `margin` and indent `indent`; returns (first line's text x, second line's text x).
fn wingdings_hang(c: &str, pct: f64, margin: f64, indent: f64) -> (f64, f64) {
    let text = "Wrapping words go on and on so the paragraph needs at least two or three lines here";
    let (p, mut sh) = setup(text, 300.0, 400.0);
    let para = &mut sh.text.as_mut().unwrap().paragraphs[0];
    for r in &mut para.runs {
        r.props.size = Some(24.0);
    }
    para.props.bullet = Some(Bullet::Char { char: c.into() });
    para.props.bullet_font = Some("Wingdings".into());
    para.props.bullet_size = Some(pct);
    para.props.margin_left = Some(margin);
    para.props.indent = Some(indent);
    let l = lay(&p, &sh, 300.0, 400.0);
    assert!(l.lines.len() >= 2, "{} lines", l.lines.len());
    (l.lines[0].caret_x[0], l.lines[1].caret_x[0])
}

#[test]
fn bullet_overflow_gap_wingdings_diamond_cluster() {
    // marL 13.625, indent -13.625: the bullet sits at the margin's left edge (0), its 21.384pt
    // advance overflows the hang, and the text starts at 21.384 = margin + 7.759.
    let (first, rest) = wingdings_hang("v", 1.0, 13.625, -13.625);
    let want = 0.891 * 24.0 - 13.625;
    assert!((first - rest - want).abs() < 0.3, "first {first} rest {rest}: text starts {} right of the margin, want {want}", first - rest);
}

#[test]
fn bullet_overflow_gap_wingdings_square() {
    // marL 36, indent -12: bullet at 24, advance 0.747 x 24 = 17.928, text at 41.928.
    let (first, rest) = wingdings_hang("n", 1.0, 36.0, -12.0);
    let want = 24.0 + 0.747 * 24.0 - 36.0;
    assert!((first - rest - want).abs() < 0.3, "first {first} rest {rest}: text starts {} right of the margin, want {want}", first - rest);
}

#[test]
fn bullet_overflow_gap_fitting_bullet_keeps_the_margin() {
    // Guard: 0x6E at 60% (10.76pt) fits an 18pt hang, so the first line starts at the margin.
    let (first, rest) = wingdings_hang("n", 0.6, 36.0, -18.0);
    assert!((first - rest).abs() < 0.5, "first {first} rest {rest}");
}
