//! Wingdings 2 negative digits and ballot X in run text draw through Unicode fallback glyphs.

use deckcraft_fonts::FontDb;
use deckcraft_geom::Rect;
use deckcraft_model::defaults;
use deckcraft_model::resolve::Ctx;
use deckcraft_model::text::{Bullet, TextBody};
use deckcraft_model::{LayoutType, Presentation, Xfrm};
use deckcraft_text::{GlyphRun, NoFields, Opts, layout};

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
