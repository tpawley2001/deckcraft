//! A symbol the run's font lacks is drawn by PowerPoint from an Arial-metric fallback (measured on
//! PowerPoint's PDF export: a 32 pt Book Antiqua "♥  Confusion" puts "Confusion" 34.94 pt after the
//! heart's origin, the heart advancing 18.94 pt = 0.592 em; Arial's / Liberation Sans' U+2665 is
//! 0.5938 em), and the spaces after it stay in the run's font (8.0 pt each in Book Antiqua).

use deckcraft_geom::Rect;
use deckcraft_model::defaults;
use deckcraft_model::resolve::Ctx;
use deckcraft_model::text::{Bullet, TextBody};
use deckcraft_model::{LayoutType, Presentation, Xfrm};
use deckcraft_text::{GlyphRun, NoFields, Opts, layout};

fn lay(text: &str, font: &str, size: f64) -> Vec<GlyphRun> {
    let mut p = Presentation::default();
    let lay = defaults::layout_of_kind(&p, LayoutType::TitleAndContent).expect("layout");
    let mut s = defaults::new_slide(&mut p, lay).expect("slide");
    let mut body = s.shapes.remove(1);
    body.xfrm = Some(Xfrm::new(0.0, 0.0, 800.0, 300.0));
    body.text = Some(TextBody::from_text(text));
    let para = &mut body.text.as_mut().expect("text").paragraphs[0];
    para.props.bullet = Some(Bullet::None);
    for r in &mut para.runs {
        r.props.font = Some(font.into());
        r.props.size = Some(size);
    }
    s.shapes = vec![body.clone()];
    p.slides = vec![std::sync::Arc::new(s)];
    let ctx = Ctx::for_slide(&p, &p.slides[0]).expect("ctx");
    let opts = Opts { rect: Rect::new(0.0, 0.0, 800.0, 300.0), fields: &NoFields, prompt_color: None, no_shrink: true };
    layout(&ctx, &body, body.text.as_ref().expect("text"), &opts).runs
}

/// Pen x of paragraph character `i` and the family of the face drawing it.
fn at(runs: &[GlyphRun], i: usize) -> (f64, String) {
    for r in runs {
        for (k, (ci, _)) in r.cells.iter().enumerate() {
            if *ci == i {
                return (r.glyphs[k].1, r.face.family.clone());
            }
        }
    }
    panic!("no glyph for character {i}");
}

#[test]
fn heart_advance_matches_powerpoint() {
    let runs = lay("\u{2665}  Confusion, restlessness", "Book Antiqua", 32.0);
    let (x0, _) = at(&runs, 0);
    let (x1, _) = at(&runs, 1);
    assert!((x1 - x0 - 18.94).abs() <= 0.6, "heart advance {:.2} pt, PowerPoint 18.94", x1 - x0);
}

#[test]
fn text_after_the_heart_starts_where_powerpoint_starts_it() {
    let runs = lay("\u{2665}  Confusion, restlessness", "Book Antiqua", 32.0);
    let (x0, _) = at(&runs, 0);
    let (xc, _) = at(&runs, 3);
    assert!((xc - x0 - 34.94).abs() <= 1.0, "'Confusion' starts {:.2} pt after the heart, PowerPoint 34.94", xc - x0);
}

#[test]
fn spaces_after_the_symbol_stay_in_the_run_face() {
    let runs = lay("\u{2665}  Confusion", "Book Antiqua", 32.0);
    let (_, word) = at(&runs, 3);
    for i in [1, 2] {
        let (_, f) = at(&runs, i);
        assert_eq!(f, word, "space {i} drawn in {f}, the run's text in {word}");
    }
}

#[test]
fn cjk_fallback_is_unchanged() {
    let runs = lay("A\u{4E2D}B", "Book Antiqua", 24.0);
    let (_, f) = at(&runs, 1);
    assert_ne!(f, "Liberation Sans", "CJK must keep its own fallback order");
}
