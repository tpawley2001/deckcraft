//! Mouse Over actions on text runs (`a:rPr/a:hlinkMouseOver`): pointing at the text runs the action
//! once, with no click, as a shape's own Mouse Over action does.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::*;
use deckcraft_model::text::{Action, Align, Anchor, Hyperlink, Paragraph, Run, RunProps, TextBody};

fn link(action: Action) -> Hyperlink {
    Hyperlink {
        action,
        tooltip: String::new(),
        highlight_click: false,
        sound: None,
        stop_sound: false,
        zoom_return: None,
        history: None,
        target_frame: None,
    }
}

/// Two slides; slide 1 holds a text box covering the middle half of the slide (a quarter inset on
/// every side) with one centred line of 40 pt text, anchored in the middle. The run carries
/// `hover` and `click` as given; the shape itself has no action.
fn deck(hover: Option<Hyperlink>, click: Option<Hyperlink>) -> Presentation {
    let mut doc = Presentation::default();
    doc.slides.push(std::sync::Arc::new(deckcraft_model::Slide { id: deckcraft_model::SlideId(7001), ..Default::default() }));
    let (w, h) = (doc.slide_size.width, doc.slide_size.height);
    let props = RunProps { size: Some(40.0), hover, link: click, ..Default::default() };
    let mut para = Paragraph { runs: vec![Run::with("Point at this", props)], ..Default::default() };
    para.props.align = Some(Align::Center);
    let mut body = TextBody { paragraphs: vec![para], ..Default::default() };
    body.body.anchor = Some(Anchor::Middle);
    let shape = deckcraft_model::Shape {
        id: deckcraft_model::ShapeId(9101),
        xfrm: Some(deckcraft_geom::Xfrm::new(w / 4.0, h / 4.0, w / 2.0, h / 2.0)),
        text: Some(body),
        ..Default::default()
    };
    std::sync::Arc::make_mut(&mut doc.slides[0]).shapes.push(shape);
    doc
}

/// A slide show of `doc` in a 1000x700 window, the pointer resting in a corner (off the text box).
fn show_harness(doc: Presentation) -> egui_kittest::Harness<'static, SlideApp> {
    let mut session = deckcraft_engine::Session::with_new();
    session.active_mut().unwrap().doc = std::sync::Arc::new(doc);
    let app = SlideApp::new(session, crate::Services::default());
    let mut harness =
        egui_kittest::Harness::builder().with_context_setup(crate::framework::install_headless).with_size(vec2(1000.0, 700.0)).build_ui_state(
            |ui, app: &mut SlideApp| {
                app.logic(ui.ctx());
                app.ui(ui);
            },
            app,
        );
    harness.run_steps(3);
    harness.state_mut().start_show(0, false);
    harness.hover_at(pos2(20.0, 20.0));
    harness.run_steps(2);
    harness
}

/// Point at `(x, y)` in the window, no click. The 16:9 slide fills the 1000 px width, so the
/// window's centre (500, 350) is the slide's centre: the middle of the text line.
fn point(harness: &mut egui_kittest::Harness<'static, SlideApp>, x: f32, y: f32) {
    harness.hover_at(pos2(x, y));
    harness.run_steps(3);
}

fn shown_slide(harness: &egui_kittest::Harness<'static, SlideApp>) -> Option<usize> {
    harness.state().show.as_ref().map(|s| s.state.slide)
}

#[test]
fn pointing_at_text_with_a_mouse_over_action_runs_it() {
    let mut harness = show_harness(deck(Some(link(Action::NextSlide)), None));
    assert_eq!(shown_slide(&harness), Some(0));
    point(&mut harness, 500.0, 350.0);
    assert_eq!(shown_slide(&harness), Some(1), "the text's mouse-over action runs with no click");
}

#[test]
fn pointing_inside_the_box_but_off_the_text_does_nothing() {
    let mut harness = show_harness(deck(Some(link(Action::NextSlide)), None));
    // Inside the text box (slide x 1/4..3/4, y 1/4..3/4 of 1000x562.5 px from y=68.75), near its
    // top-left corner, well away from the single centred line.
    point(&mut harness, 262.0, 212.0);
    assert_eq!(shown_slide(&harness), Some(0), "only the text itself carries the action");
}

#[test]
fn a_click_link_on_text_does_nothing_on_hover() {
    let mut harness = show_harness(deck(None, Some(link(Action::NextSlide))));
    point(&mut harness, 500.0, 350.0);
    assert_eq!(shown_slide(&harness), Some(0), "a click link waits for a click");
}

fn wav(secs: f64) -> Vec<u8> {
    let len = (8_000.0 * secs) as u32 * 2;
    let mut b = Vec::new();
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + len).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    for v in [16u32, 1 | (1 << 16), 8_000, 16_000, 2 | (16 << 16)] {
        b.extend_from_slice(&v.to_le_bytes());
    }
    b.extend_from_slice(b"data");
    b.extend_from_slice(&len.to_le_bytes());
    b.resize(b.len() + len as usize, 0);
    b
}

fn action_sound_playing(harness: &egui_kittest::Harness<'static, SlideApp>) -> bool {
    harness.state().media.is_playing(super::media::ACTION_SOUND)
}

#[test]
fn the_text_action_runs_once_per_entry() {
    // A sound-only mouse-over action on the text: it stays on the slide, so entries can be counted.
    let mut doc = deck(None, None);
    let buzz = doc.add_media("buzz.wav", "audio/wav", wav(30.0)).unwrap();
    let sound = Hyperlink { sound: Some(buzz), ..link(Action::NoAction) };
    // The default deck's first slide holds placeholders too: find the text box by id.
    let slide = std::sync::Arc::make_mut(&mut doc.slides[0]);
    let text = slide.shapes.iter_mut().find(|s| s.id == deckcraft_model::ShapeId(9101)).unwrap().text.as_mut().unwrap();
    text.paragraphs[0].runs[0].props.hover = Some(sound);
    let mut harness = show_harness(doc);
    assert!(!action_sound_playing(&harness), "nothing plays before the pointer reaches the text");
    point(&mut harness, 500.0, 350.0);
    assert!(action_sound_playing(&harness), "the text's hover sound plays");
    assert_eq!(shown_slide(&harness), Some(0), "a sound-only hover stays on the slide");
    harness.state_mut().media.stop(super::media::ACTION_SOUND);
    point(&mut harness, 505.0, 352.0);
    assert!(!action_sound_playing(&harness), "moving within the same text does not run it again");
    point(&mut harness, 20.0, 20.0);
    point(&mut harness, 500.0, 350.0);
    assert!(action_sound_playing(&harness), "leaving and coming back runs it again");
}
