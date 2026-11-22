//! Wingdings 2 codes measured against PowerPoint's PDF output: 0x75, 0x76 and 0x77 are the digits
//! 1, 2 and 3 in white on a solid black circle; 0xD2 is the heavy ballot X.

use deckcraft_fonts::FontDb;
use deckcraft_geom::Rect;
use deckcraft_model::defaults;
use deckcraft_model::resolve::Ctx;
use deckcraft_model::text::{Bullet, TextBody};
use deckcraft_model::{LayoutType, Presentation, Xfrm};
use deckcraft_text::map_symbol_bullet;
use deckcraft_text::{GlyphRun, NoFields, Opts, layout};

const MEASURED: [(u32, &str); 4] = [(0x75, "\u{2776}"), (0x76, "\u{2777}"), (0x77, "\u{2778}"), (0xd2, "\u{2718}")];

#[test]
fn wingdings2_negative_digits_and_ballot_x_bullets() {
    for (code, want) in MEASURED {
        for c in [code, 0xf000 | code] {
            let s = char::from_u32(c).map(String::from).unwrap_or_default();
            assert_eq!(map_symbol_bullet(&s, Some("Wingdings 2")), want, "Wingdings 2 U+{c:04X}");
        }
    }
}

#[test]
fn unmeasured_digit_codes_keep_the_fallback_dot() {
    for code in [0x78u32, 0xf078, 0x7e, 0xf07e] {
        let s = char::from_u32(code).map(String::from).unwrap_or_default();
        assert_eq!(map_symbol_bullet(&s, Some("Wingdings 2")), "\u{2022}", "Wingdings 2 U+{code:04X}");
    }
}

#[test]
fn wingdings2_run_codes_draw_real_unicode_glyphs() {
    if FontDb::global().has_family("Wingdings 2") {
        eprintln!("skipped: Wingdings 2 is installed");
        return;
    }
    let text = "\u{F075}\u{F076}\u{F077}\u{F0D2}";
    let want = ['\u{2776}', '\u{2777}', '\u{2778}', '\u{2718}'];
    let mut p = Presentation::default();
    let layout_id = defaults::layout_of_kind(&p, LayoutType::TitleAndContent).expect("layout");
    let mut slide = defaults::new_slide(&mut p, layout_id).expect("slide");
    let mut body = slide.shapes.remove(1);
    body.xfrm = Some(Xfrm::new(0.0, 0.0, 600.0, 300.0));
    body.text = Some(TextBody::from_text(text));
    let para = &mut body.text.as_mut().expect("text").paragraphs[0];
    para.props.bullet = Some(Bullet::None);
    for run in &mut para.runs {
        run.props.font = Some("Arial".into());
        run.props.font_sym = Some("Wingdings 2".into());
        run.props.size = Some(24.0);
    }
    slide.shapes = vec![body.clone()];
    p.slides = vec![std::sync::Arc::new(slide)];
    let ctx = Ctx::for_slide(&p, &p.slides[0]).expect("ctx");
    let opts = Opts { rect: Rect::new(0.0, 0.0, 600.0, 300.0), fields: &NoFields, prompt_color: None, no_shrink: false };
    let runs: Vec<GlyphRun> = layout(&ctx, &body, body.text.as_ref().expect("text"), &opts).runs;
    for (i, want) in want.into_iter().enumerate() {
        let (glyph, run) = runs
            .iter()
            .find_map(|run| run.cells.iter().enumerate().find(|(_, (index, _))| *index == i).map(|(k, _)| (run.glyphs[k], run)))
            .unwrap_or_else(|| panic!("no shaped glyph for character {i}"));
        assert_eq!(glyph.0, run.face.glyph_for(want), "character {i} should draw U+{:04X}", want as u32);
        assert_ne!(glyph.0, 0, "character {i} drew .notdef");
        assert!(run.face.advance(glyph.0) > 0.0, "character {i} has no advance");
    }
}
