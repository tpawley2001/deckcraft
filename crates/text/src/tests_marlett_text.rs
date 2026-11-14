//! Text set in the Windows "Marlett" symbol font when Marlett is not installed. Old .ppt decks put
//! a one-character Marlett run "h" (code 0x68, also stored as U+F068) in front of list lines:
//! Marlett's glyph there is a round bullet dot, and PowerPoint draws a dot (its PDF text layer
//! carries U+F068). The run must draw U+2022, never the Latin letter "h" of a fallback face.

use deckcraft_model::defaults;
use deckcraft_model::text::{Bullet, TextBody};
use deckcraft_model::{LayoutType, Presentation, Xfrm};

use super::{Ctx, FontDb, NoFields, Opts, Rect, Shape, TextLayout, layout};

fn lay_run(text: &str, font: &str) -> TextLayout {
    let mut p = Presentation::default();
    let lay = defaults::layout_of_kind(&p, LayoutType::TitleAndContent).unwrap();
    let mut s = defaults::new_slide(&mut p, lay).expect("slide");
    let mut body: Shape = s.shapes.remove(1);
    body.xfrm = Some(Xfrm::new(0.0, 0.0, 400.0, 200.0));
    let mut tb = TextBody::from_text(text);
    tb.paragraphs[0].props.bullet = Some(Bullet::None);
    tb.paragraphs[0].runs[0].props.font = Some(font.into());
    body.text = Some(tb);
    s.shapes = vec![body.clone()];
    p.slides = vec![std::sync::Arc::new(s)];
    let ctx = Ctx::for_slide(&p, &p.slides[0]).unwrap();
    layout(
        &ctx,
        &body,
        body.text.as_ref().unwrap(),
        &Opts { rect: Rect::new(0.0, 0.0, 400.0, 200.0), fields: &NoFields, prompt_color: None, no_shrink: false },
    )
}

/// The glyphs of the first run, and whether each is the face's glyph for `c`.
fn draws(l: &TextLayout, c: char) -> bool {
    let run = l.runs.iter().find(|r| !r.glyphs.is_empty()).expect("a drawn run");
    let g = run.face.glyph_for(c);
    g != 0 && run.glyphs.iter().any(|x| x.0 == g)
}

#[test]
fn marlett_h_draws_a_bullet_dot() {
    if FontDb::global().has_family("Marlett") {
        return; // installed: its own glyph is drawn
    }
    for (text, font) in [("h", "Marlett"), ("\u{F068}", "Marlett"), ("h", " marlett ")] {
        let l = lay_run(text, font);
        assert!(draws(&l, '\u{2022}'), "{text:?} in {font:?} does not draw a bullet dot");
        assert!(!draws(&l, 'h'), "{text:?} in {font:?} draws the letter h");
    }
}

#[test]
fn text_fonts_keep_their_letters() {
    // Guard (passes today): "h" in Arial is the letter.
    let l = lay_run("h", "Arial");
    assert!(draws(&l, 'h'));
}

#[test]
fn marlett_size_grip_draws_the_triangle() {
    if FontDb::global().has_family("Marlett") {
        return;
    }
    for text in ["p", "\u{F070}"] {
        let l = lay_run(text, "Marlett");
        assert!(draws(&l, '\u{25E2}'), "{text:?} must draw the size-grip substitute");
        assert!(!draws(&l, 'p'), "{text:?} must not draw the Latin letter");
    }
}
