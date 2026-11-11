//! Text in the Symbol font stored the way PowerPoint saves it, as private-use characters U+F000 +
//! code (ECMA-376 Part 1 §21.1.2.3.10), draws the Symbol encoding's character when no face named
//! "Symbol" is installed, exactly like the low-byte codes: PowerPoint's PDF export of a legacy deck
//! draws a Symbol run stored as U+F073 as σ and U+F044 as Δ. Other fonts are unaffected.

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
fn symbol_pua_letters_draw_greek() {
    let runs = lay_font("\u{f073}\u{f044}\u{f061}\u{f070}", "Symbol");
    for (i, want) in [(0, '\u{3c3}'), (1, '\u{394}'), (2, '\u{3b1}'), (3, '\u{3c0}')] {
        assert_draws(&runs, i, want, "Symbol private-use letters");
    }
}

#[test]
fn symbol_pua_maths_codes_draw_their_signs() {
    let runs = lay_font("\u{f0b1}\u{f02d}", "Symbol");
    for (i, want) in [(0, '\u{b1}'), (1, '\u{2212}')] {
        assert_draws(&runs, i, want, "Symbol private-use maths codes");
    }
}

#[test]
fn symbol_pua_digits_and_brackets_draw_ascii() {
    let runs = lay_font("\u{f031}\u{f028}", "Symbol");
    for (i, want) in [(0, '1'), (1, '(')] {
        assert_draws(&runs, i, want, "Symbol private-use digits");
    }
}

#[test]
fn symbol_pua_after_plain_text_in_one_run() {
    // "by " then sigma, all in one Symbol run: index 3 draws sigma.
    let runs = lay_font("by \u{f073}", "Symbol");
    assert_draws(&runs, 3, '\u{3c3}', "Symbol private-use after text");
}

#[test]
fn private_use_in_other_fonts_is_not_remapped() {
    let runs = lay_font("\u{f073}", "Arial");
    let (gid, run) = glyph_of(&runs, 0);
    assert!(!(run.face.covers('\u{3c3}') && gid == run.face.glyph_for('\u{3c3}')), "U+F073 in Arial must not draw sigma");
}
