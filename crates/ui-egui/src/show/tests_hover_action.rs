//! Mouse Over actions (`a:hlinkHover`): pointing at a shape runs its hover action and plays its
//! sound, with no click.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::*;
use deckcraft_model::text::{Action, Hyperlink};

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

fn link(action: Action, sound: Option<deckcraft_model::MediaId>) -> Hyperlink {
    Hyperlink {
        action,
        tooltip: String::new(),
        highlight_click: false,
        sound,
        stop_sound: false,
        zoom_return: None,
        history: None,
        target_frame: None,
    }
}

fn two_slides() -> Presentation {
    let mut doc = Presentation::default();
    doc.slides.push(std::sync::Arc::new(deckcraft_model::Slide { id: deckcraft_model::SlideId(7001), ..Default::default() }));
    doc
}

/// A shape covering the middle of the slide (a quarter inset on every side).
fn button(id: u32, doc: &Presentation, click: Option<Hyperlink>, hover: Option<Hyperlink>) -> deckcraft_model::Shape {
    let (w, h) = (doc.slide_size.width, doc.slide_size.height);
    deckcraft_model::Shape {
        id: deckcraft_model::ShapeId(id),
        xfrm: Some(deckcraft_geom::Xfrm::new(w / 4.0, h / 4.0, w / 2.0, h / 2.0)),
        click,
        hover,
        ..Default::default()
    }
}

/// A slide show of `doc` in a 1000x700 window, the pointer resting in a corner (off the button).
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

/// Move the pointer onto the middle of the slide (inside the button), no click.
fn point_at_middle(harness: &mut egui_kittest::Harness<'static, SlideApp>) {
    harness.hover_at(pos2(500.0, 350.0));
    harness.run_steps(3);
}

fn shown_slide(harness: &egui_kittest::Harness<'static, SlideApp>) -> Option<usize> {
    harness.state().show.as_ref().map(|s| s.state.slide)
}

fn action_sound_playing(harness: &egui_kittest::Harness<'static, SlideApp>) -> bool {
    harness.state().media.is_playing(super::media::ACTION_SOUND)
}

#[test]
fn pointing_at_a_sound_only_hover_action_plays_its_sound() {
    let mut doc = two_slides();
    let buzz = doc.add_media("buzz.wav", "audio/wav", wav(30.0)).unwrap();
    let b = button(9001, &doc, None, Some(link(Action::NoAction, Some(buzz))));
    std::sync::Arc::make_mut(&mut doc.slides[0]).shapes.push(b);
    let mut harness = show_harness(doc);
    assert!(!action_sound_playing(&harness), "nothing plays before the pointer reaches the button");
    point_at_middle(&mut harness);
    assert!(action_sound_playing(&harness), "the hover sound plays");
    assert_eq!(shown_slide(&harness), Some(0), "a sound-only hover stays on the slide");
}

#[test]
fn pointing_at_a_next_slide_hover_action_advances_without_a_click() {
    let mut doc = two_slides();
    let b = button(9001, &doc, None, Some(link(Action::NextSlide, None)));
    std::sync::Arc::make_mut(&mut doc.slides[0]).shapes.push(b);
    let mut harness = show_harness(doc);
    assert_eq!(shown_slide(&harness), Some(0));
    point_at_middle(&mut harness);
    assert_eq!(shown_slide(&harness), Some(1), "the mouse-over action runs");
}

#[test]
fn a_click_action_does_nothing_on_hover() {
    let mut doc = two_slides();
    let buzz = doc.add_media("buzz.wav", "audio/wav", wav(30.0)).unwrap();
    let b = button(9001, &doc, Some(link(Action::NextSlide, Some(buzz))), None);
    std::sync::Arc::make_mut(&mut doc.slides[0]).shapes.push(b);
    let mut harness = show_harness(doc);
    point_at_middle(&mut harness);
    assert_eq!(shown_slide(&harness), Some(0), "a click action waits for a click");
    assert!(!action_sound_playing(&harness));
}

#[test]
fn staying_on_the_shape_does_not_run_the_hover_action_again() {
    let mut doc = two_slides();
    let buzz = doc.add_media("buzz.wav", "audio/wav", wav(30.0)).unwrap();
    let b = button(9001, &doc, None, Some(link(Action::NoAction, Some(buzz))));
    std::sync::Arc::make_mut(&mut doc.slides[0]).shapes.push(b);
    let mut harness = show_harness(doc);
    point_at_middle(&mut harness);
    assert!(action_sound_playing(&harness));
    harness.state_mut().media.stop(super::media::ACTION_SOUND);
    harness.hover_at(pos2(510.0, 355.0));
    harness.run_steps(3);
    assert!(!action_sound_playing(&harness), "moving inside the shape does not run it again");
    harness.hover_at(pos2(20.0, 20.0));
    harness.run_steps(2);
    point_at_middle(&mut harness);
    assert!(action_sound_playing(&harness), "leaving and coming back runs it again");
}
