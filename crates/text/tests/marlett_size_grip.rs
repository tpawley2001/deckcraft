//! Marlett's "p" (0x70, U+F070) is the window size grip. PowerPoint draws Marlett's glyph, whose
//! advance is 1000/1000 em (measured on PowerPoint's PDF export of a deck with a Marlett "p" bullet:
//! the embedded Marlett CIDFont has `/DW 1000` and ToUnicode U+F070). Without Marlett installed the
//! grip is drawn as U+25E2 with that 1-em advance, not as the Latin letter "p".

use deckcraft_geom::Rect;
use deckcraft_model::defaults;
use deckcraft_model::resolve::Ctx;
use deckcraft_model::text::{Bullet, TextBody};
use deckcraft_model::{LayoutType, Presentation, Xfrm};
use deckcraft_text::{GlyphRun, NoFields, Opts, layout, map_symbol_bullet};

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

/// Pen x of paragraph character `i`.
fn x_of(runs: &[GlyphRun], i: usize) -> f64 {
    for r in runs {
        for (k, (ci, _)) in r.cells.iter().enumerate() {
            if *ci == i {
                return r.glyphs[k].1;
            }
        }
    }
    panic!("no glyph for character {i}");
}

#[test]
fn marlett_p_bullet_is_the_size_grip() {
    assert_eq!(map_symbol_bullet("p", Some("Marlett")), "\u{25E2}");
    assert_eq!(map_symbol_bullet("\u{F070}", Some("Marlett")), "\u{25E2}");
    assert_eq!(map_symbol_bullet("h", Some("Marlett")), "\u{2022}");
}

#[test]
fn marlett_size_grip_advances_one_em() {
    for text in ["pp", "\u{F070}\u{F070}"] {
        let runs = lay(text, "Marlett", 32.0);
        let adv = x_of(&runs, 1) - x_of(&runs, 0);
        assert!((adv - 32.0).abs() <= 0.6, "{text:?}: grip advance {adv:.2} pt at 32 pt, PowerPoint 32.00");
    }
}
