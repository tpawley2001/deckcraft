//! A missing family drawn by its design look-alike (Book Antiqua -> Domitian) still takes symbols the
//! original family lacks from the Arial-metric fallback, as PowerPoint does: a 32 pt Book Antiqua heart
//! advances 18.94 pt on PowerPoint's PDF export (Liberation Sans' U+2665 is 0.5938 em).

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

fn look_alike_active(family: &str, look_alike: &str) -> bool {
    let db = deckcraft_fonts::FontDb::global();
    !db.has_family(family) && db.has_family(look_alike)
}

#[test]
fn book_antiqua_heart_comes_from_the_symbol_fallback() {
    if !look_alike_active("Book Antiqua", "Domitian") {
        return;
    }
    let runs = lay("\u{2665}  Confusion", "Book Antiqua", 32.0);
    let (x0, heart) = at(&runs, 0);
    let (x1, _) = at(&runs, 1);
    assert_eq!(heart, "Liberation Sans", "heart face");
    assert!((x1 - x0 - 18.94).abs() <= 0.6, "heart advance {:.2} pt, PowerPoint 18.94", x1 - x0);
}

#[test]
fn letters_still_come_from_the_look_alike() {
    if !look_alike_active("Book Antiqua", "Domitian") {
        return;
    }
    let runs = lay("\u{2665}  Confusion", "Book Antiqua", 32.0);
    assert_eq!(at(&runs, 3).1, "Domitian", "'C' face");
    assert_eq!(at(&runs, 1).1, "Domitian", "space after the heart stays in the run face");
}

#[test]
fn palatino_arrow_and_square_fall_back() {
    if !look_alike_active("Palatino Linotype", "Domitian") {
        return;
    }
    let runs = lay("\u{2192}A\u{25A0}", "Palatino Linotype", 24.0);
    assert_eq!(at(&runs, 0).1, "Liberation Sans", "arrow");
    assert_eq!(at(&runs, 1).1, "Domitian", "letter");
    assert_eq!(at(&runs, 2).1, "Liberation Sans", "black square");
}

#[test]
fn bullet_and_dash_stay_in_the_look_alike() {
    if !look_alike_active("Book Antiqua", "Domitian") {
        return;
    }
    let runs = lay("a\u{2022}b\u{2013}c", "Book Antiqua", 24.0);
    assert_eq!(at(&runs, 1).1, "Domitian", "U+2022 is outside the symbol ranges");
    assert_eq!(at(&runs, 3).1, "Domitian", "U+2013 is outside the symbol ranges");
}
