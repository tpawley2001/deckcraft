//! A character typed in a symbol font inside an ordinary run is stored as U+F000 + code with the
//! symbol font named only in `a:sym` (ECMA-376 Part 1 §21.1.2.3.10), the run's Latin font
//! unchanged. When that symbol font is not installed, the private-use codes draw the character the
//! font's legacy encoding stands for (PowerPoint's PDF export of a legacy deck draws U+F06C U+F02F
//! U+F064 U+F06C with `a:sym` "Symbol" as λ/δλ), instead of missing-glyph boxes. Other characters of
//! the run keep the Latin font and are not remapped. Each test skips when its font is installed.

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

#[test]
fn pua_codes_in_absent_sym_symbol_draw_greek() {
    if installed("Symbol") {
        eprintln!("skipped: a Symbol face is installed");
        return;
    }
    let runs = lay("\u{f06c}\u{f02f}\u{f064}\u{f06c} ~ 100", "Arial", Some("Symbol"));
    for (i, want) in [(0, '\u{3bb}'), (1, '/'), (2, '\u{3b4}'), (3, '\u{3bb}')] {
        assert_draws(&runs, i, want, "a:sym Symbol private-use codes");
    }
    // The text after the symbols is ordinary text in the run's Latin font.
    assert_draws(&runs, 5, '~', "plain text after the symbols");
    let (_, tilde) = glyph_of(&runs, 5);
    let (_, digit) = glyph_of(&runs, 7);
    assert_eq!(tilde.face.family, digit.face.family, "'~' and '1' share the Latin face");
}

#[test]
fn ascii_letters_in_a_run_with_absent_sym_symbol_are_not_remapped() {
    if installed("Symbol") {
        eprintln!("skipped: a Symbol face is installed");
        return;
    }
    // Only the private-use codes belong to the symbol font: "a" stays "a" (a Latin-Symbol run
    // would draw it as α), U+F061 draws α.
    let runs = lay("a\u{f061}", "Arial", Some("Symbol"));
    assert_draws(&runs, 0, 'a', "ASCII letter in a run with a:sym Symbol");
    assert_draws(&runs, 1, '\u{3b1}', "a:sym Symbol private-use alpha");
}

#[test]
fn pua_codes_in_absent_sym_zapf_draw_dingbats() {
    if installed("Monotype Sorts") {
        eprintln!("skipped: a Monotype Sorts face is installed");
        return;
    }
    // ZapfDingbats code 0x6C is the black circle.
    let runs = lay("x\u{f06c}", "Arial", Some("Monotype Sorts"));
    assert_draws(&runs, 0, 'x', "ASCII letter in a run with a:sym Monotype Sorts");
    assert_draws(&runs, 1, '\u{25cf}', "a:sym Monotype Sorts private-use code");
}

#[test]
fn runs_without_sym_are_unchanged() {
    // Guard: plain text with no symbol font draws its own characters.
    let runs = lay("a/d l", "Arial", None);
    for (i, want) in [(0, 'a'), (1, '/'), (2, 'd'), (4, 'l')] {
        assert_draws(&runs, i, want, "plain run");
    }
}
