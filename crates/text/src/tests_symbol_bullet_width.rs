//! Wingdings bullets take Wingdings' own advance width, not the width of the stand-in glyph
//! drawn when Wingdings isn't installed, when deciding whether the bullet fits in the hanging
//! indent. Widths (em) measured from PowerPoint's PDF export (the embedded Wingdings /W array):
//! 0xD8 0.794, 0x6E 0.747, 0xA7 0.458.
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
fn a_wingdings_arrow_bullet_that_fits_the_hang_keeps_the_text_at_the_margin() {
    // PowerPoint, level-2 body text: marL 58.5pt, indent -22.5pt, 24pt text, Wingdings 0xD8
    // bullet at 100%: 0.794 em x 24 = 19.06pt < 22.5pt, so the first line starts at the margin
    // like the wrapped lines (observed: both at the margin in PowerPoint's PDF).
    for c in ["\u{d8}", "\u{f0d8}"] {
        let (first, rest) = wingdings_hang(c, 1.0, 58.5, -22.5);
        assert!((first - rest).abs() < 0.5, "{c:?}: first {first} rest {rest}");
    }
}

#[test]
fn other_measured_wingdings_bullets_fit_their_hangs() {
    // 0x6E (filled square) at 60% of 24pt: 0.747 x 14.4 = 10.76pt < 18pt hang.
    let (first, rest) = wingdings_hang("n", 0.6, 36.0, -18.0);
    assert!((first - rest).abs() < 0.5, "0x6E: first {first} rest {rest}");
    // 0xA7 (small square) at 100%: 0.458 x 24 = 10.99pt < 12pt hang.
    let (first, rest) = wingdings_hang("\u{a7}", 1.0, 36.0, -12.0);
    assert!((first - rest).abs() < 0.5, "0xA7: first {first} rest {rest}");
}

#[test]
fn a_wingdings_bullet_wider_than_the_hang_still_pushes_the_first_line() {
    // 0xD8 at 100% of 24pt is 19.06pt; a 12pt hang can't hold it, so the first line's text
    // starts after the bullet, right of the margin.
    let (first, rest) = wingdings_hang("\u{d8}", 1.0, 36.0, -12.0);
    assert!(first > rest + 0.5, "first {first} rest {rest}");
}
