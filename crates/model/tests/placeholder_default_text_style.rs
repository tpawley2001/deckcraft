//! Title and body-class placeholders resolve through the master's `p:titleStyle` / `p:bodyStyle`
//! and never take `p:presentation/p:defaultTextStyle`; text boxes and plain shapes still do.
//! Measured in PowerPoint's PDF of a deck whose defaultTextStyle sets `i="1"` on every level:
//! body placeholder text is upright, runs with their own `i="1"` are italic.

use std::sync::Arc;

use deckcraft_model::resolve::{self, Ctx};
use deckcraft_model::text::{LevelStyle, Paragraph, RunProps, TextBody};
use deckcraft_model::{PhType, Placeholder, Presentation, Shape};

fn italic() -> LevelStyle {
    LevelStyle { run: RunProps { italic: Some(true), ..Default::default() }, ..Default::default() }
}

fn deck() -> Presentation {
    let mut p = Presentation::default();
    p.default_text_style.set(0, italic());
    p
}

fn ph(kind: PhType, idx: u32) -> Shape {
    Shape { ph: Some(Placeholder { kind, idx, ..Default::default() }), text: Some(TextBody::from_text("Text")), ..Default::default() }
}

fn is_italic(p: &Presentation, shape: &Shape, run: &RunProps) -> Option<bool> {
    let slide = p.slides[0].clone();
    let ctx = Ctx::for_slide(p, &slide).expect("ctx");
    resolve::run(&ctx, shape, &Paragraph::default(), run).italic
}

#[test]
fn body_and_title_placeholders_ignore_the_default_text_style() {
    let p = deck();
    for (kind, idx) in [(PhType::Body, 1), (PhType::Obj, 1), (PhType::Title, 0), (PhType::CtrTitle, 0), (PhType::SubTitle, 1)] {
        assert_eq!(is_italic(&p, &ph(kind, idx), &RunProps::default()), Some(false), "{kind:?}");
    }
}

#[test]
fn a_runs_own_italic_still_wins() {
    let p = deck();
    let own = RunProps { italic: Some(true), ..Default::default() };
    assert_eq!(is_italic(&p, &ph(PhType::Body, 1), &own), Some(true));
}

#[test]
fn the_masters_body_style_still_applies() {
    let mut p = deck();
    p.default_text_style = Default::default();
    Arc::make_mut(&mut p.masters[0]).body_style.set(0, italic());
    assert_eq!(is_italic(&p, &ph(PhType::Body, 1), &RunProps::default()), Some(true));
}

#[test]
fn text_boxes_and_shapes_keep_the_default_text_style() {
    let p = deck();
    let shape = Shape { text: Some(TextBody::from_text("Text")), ..Default::default() };
    assert_eq!(is_italic(&p, &shape, &RunProps::default()), Some(true), "a shape");
    let text_box = Shape { text_box: true, ..shape };
    assert_eq!(is_italic(&p, &text_box, &RunProps::default()), Some(true), "a text box");
}
