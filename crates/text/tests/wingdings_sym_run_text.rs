//! A character typed in Wingdings, Wingdings 2 or Webdings inside an ordinary run is stored as
//! U+F000 + code with the symbol font named only in `a:sym` (ECMA-376 Part 1 §21.1.2.3.10). When that
//! font is not installed, the code draws the same look-alike character a bullet in that font draws
//! (Wingdings 0xE0 is a right arrow), not a missing-glyph box. Other characters of the run keep the
//! Latin font. Each test skips when its symbol font is installed.

use deckcraft_fonts::FontDb;
use deckcraft_geom::Rect;
use deckcraft_model::defaults;
use deckcraft_model::resolve::Ctx;
use deckcraft_model::text::{Bullet, TextBody};
use deckcraft_model::{LayoutType, Presentation, Xfrm};
use deckcraft_text::{GlyphRun, NoFields, Opts, layout};

/// Glyph runs of one paragraph `text` in Latin font `font` with symbol font `sym`.
fn lay(text: &str, font: &str, sym: Option<&str>) -> Vec<GlyphRun> {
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
        r.props.font_sym = sym.map(Into::into);
        r.props.size = Some(24.0);
    }
    s.shapes = vec![body.clone()];
    p.slides = vec![std::sync::Arc::new(s)];
    let ctx = Ctx::for_slide(&p, &p.slides[0]).expect("ctx");
    let opts = Opts { rect: Rect::new(0.0, 0.0, 600.0, 300.0), fields: &NoFields, prompt_color: None, no_shrink: false };
    layout(&ctx, &body, body.text.as_ref().expect("text"), &opts).runs
}

/// For paragraph character index `i`, the glyph drawn and its run.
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

/// Character `i` draws the glyph of `want` in the face that draws it.
fn assert_draws(runs: &[GlyphRun], i: usize, want: char, what: &str) {
    let (gid, run) = glyph_of(runs, i);
    assert!(run.face.covers(want), "{what}: face {} has no {want:?}", run.face.family);
    assert_eq!(gid, run.face.glyph_for(want), "{what}: character {i} should draw {want:?} (U+{:04X}) in {}", want as u32, run.face.family);
}

fn installed(family: &str) -> bool {
    FontDb::global().has_family(family)
}

fn skip(sym: &str, want: char) -> bool {
    if installed(sym) {
        eprintln!("skipped: {sym} is installed");
        return true;
    }
    if !FontDb::global().families().iter().any(|f| FontDb::global().face(f, "Regular").covers(want)) {
        eprintln!("skipped: no installed font draws {want:?}");
        return true;
    }
    false
}

#[test]
fn wingdings_right_arrow_codes_draw_arrows() {
    // "a \u{F0E0} b \u{F0E8}": U+F0E0 (Wingdings right arrow) -> U+2192, U+F0E8 (heavy right arrow) -> U+2794.
    for (i, code, want) in [(2usize, '\u{F0E0}', '\u{2192}'), (2, '\u{F0E8}', '\u{2794}')] {
        if skip("Wingdings", want) {
            continue;
        }
        let text = format!("a {code} b");
        let runs = lay(&text, "Arial", Some("Wingdings"));
        let (gid, _) = glyph_of(&runs, i);
        assert_ne!(gid, 0, "U+{:04X} drew a missing-glyph box", code as u32);
        assert_draws(&runs, i, want, "Wingdings arrow");
    }
}

#[test]
fn wingdings2_check_and_webdings_triangle_draw_their_look_alikes() {
    for (sym, code, want) in [("Wingdings 2", '\u{F050}', '\u{2713}'), ("Webdings", '\u{F034}', '\u{25B6}')] {
        if skip(sym, want) {
            continue;
        }
        let runs = lay(&code.to_string(), "Arial", Some(sym));
        let (gid, _) = glyph_of(&runs, 0);
        assert_ne!(gid, 0, "{sym} U+{:04X} drew a missing-glyph box", code as u32);
        assert_draws(&runs, 0, want, sym);
    }
}

#[test]
fn ascii_letters_in_a_run_with_absent_sym_wingdings_are_not_remapped() {
    if installed("Wingdings") {
        eprintln!("skipped: Wingdings is installed");
        return;
    }
    // "\u{F0E0} OK": the arrow is mapped, the letters O and K stay Latin letters in the run's font.
    let runs = lay("\u{F0E0} OK", "Arial", Some("Wingdings"));
    for (i, want) in [(2usize, 'O'), (3, 'K')] {
        let (_, run) = glyph_of(&runs, i);
        assert!(!run.face.family.to_ascii_lowercase().contains("wingdings"), "letter drawn in {}", run.face.family);
        assert_draws(&runs, i, want, "Latin letter after a Wingdings code");
    }
}
