//! Text whose font is the Symbol font draws through the Adobe Symbol encoding even when no face
//! named "Symbol" is installed: PowerPoint draws a run in Symbol with the characters "a", "b", "g"
//! as the Greek alpha, beta and gamma (observed in PowerPoint's PDF export of a legacy deck), and
//! characters with no table entry ("1", "(") as themselves. Other fonts are unaffected.

use deckcraft_geom::Rect;
use deckcraft_model::defaults;
use deckcraft_model::resolve::Ctx;
use deckcraft_model::text::{Bullet, TextBody};
use deckcraft_model::{LayoutType, Presentation, Xfrm};
use deckcraft_text::{GlyphRun, NoFields, Opts, layout};

/// Glyph runs of one paragraph `text` whose run font (Latin) is `font`.
fn lay_font(text: &str, font: &str) -> Vec<GlyphRun> {
    let mut p = Presentation::default();
    let lay = defaults::layout_of_kind(&p, LayoutType::TitleAndContent).expect("layout");
    let mut s = defaults::new_slide(&mut p, lay).expect("slide");
    let mut body = s.shapes.remove(1);
    body.xfrm = Some(Xfrm::new(0.0, 0.0, 600.0, 300.0));
    body.text = Some(TextBody::from_text(text));
    let para = &mut body.text.as_mut().expect("text").paragraphs[0];
    para.props.bullet = Some(Bullet::None);
    for r in &mut para.runs {
        r.props.font = Some(font.into());
        r.props.size = Some(24.0);
    }
    s.shapes = vec![body.clone()];
    p.slides = vec![std::sync::Arc::new(s)];
    let ctx = Ctx::for_slide(&p, &p.slides[0]).expect("ctx");
    let opts = Opts { rect: Rect::new(0.0, 0.0, 600.0, 300.0), fields: &NoFields, prompt_color: None, no_shrink: false };
    layout(&ctx, &body, body.text.as_ref().expect("text"), &opts).runs
}

/// For paragraph character index `i`, the glyph drawn and its face.
fn glyph_of(runs: &[GlyphRun], i: usize) -> (u32, &GlyphRun) {
    for r in runs {
        for (k, (ci, _)) in r.cells.iter().enumerate() {
            if *ci == i {
                return (r.glyphs[k].0, r);
            }
        }
    }
    panic!("no glyph for character {i}");
}

/// Character `i` of the laid-out text draws the glyph of `want` in the face that draws it.
fn assert_draws(runs: &[GlyphRun], i: usize, want: char, what: &str) {
    let (gid, run) = glyph_of(runs, i);
    assert!(run.face.covers(want), "{what}: face {} has no {want:?}", run.face.family);
    assert_eq!(gid, run.face.glyph_for(want), "{what}: character {i} should draw {want:?} (U+{:04X}) in {}", want as u32, run.face.family);
}

#[test]
fn symbol_font_letters_draw_greek() {
    // a -> α, b -> β, g -> γ (Adobe Symbol encoding 0x61, 0x62, 0x67); D -> Δ (0x44), p -> π (0x70).
    let runs = lay_font("abgDp", "Symbol");
    for (i, want) in [(0, 'α'), (1, 'β'), (2, 'γ'), (3, 'Δ'), (4, 'π')] {
        assert_draws(&runs, i, want, "Symbol letters");
    }
}

#[test]
fn symbol_font_maths_codes_draw_their_signs() {
    // 0xB1 ± and 0xB0 ° stored as Latin-1 characters; 0x2D is the minus sign U+2212, 0x22 is ∀.
    let runs = lay_font("\u{b1}\u{b0}-\"", "Symbol");
    for (i, want) in [(0, '±'), (1, '°'), (2, '\u{2212}'), (3, '∀')] {
        assert_draws(&runs, i, want, "Symbol maths codes");
    }
}

#[test]
fn symbol_font_digits_and_brackets_stay() {
    let runs = lay_font("1(2)", "Symbol");
    for (i, want) in [(0, '1'), (1, '('), (2, '2'), (3, ')')] {
        assert_draws(&runs, i, want, "Symbol digits");
    }
}

#[test]
fn other_fonts_are_unchanged() {
    let runs = lay_font("abg", "Arial");
    for (i, want) in [(0, 'a'), (1, 'b'), (2, 'g')] {
        assert_draws(&runs, i, want, "Arial");
    }
}
