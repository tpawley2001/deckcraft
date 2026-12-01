//! Save as Picture… on a shape's right-click menu (#1073): the selected shapes as one picture,
//! through the save picker on the desktop or as a download in the browser.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::Path;
use std::sync::Arc;

use craft::host::{Picked, ScriptedFiles};
use deckcraft_geom::Point;
use egui::{Event, Modifiers, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use serde_json::json;

use crate::{Services, Session, SlideApp};

/// A blank slide with one 200 × 100 pt rectangle at (100, 100); selected when `selected`.
fn deck(selected: bool) -> Session {
    let mut s = Session::with_new();
    s.execute("slide.layout", &json!({"layout": "blank"})).unwrap();
    s.execute("shape.insert", &json!({"preset": "rect", "rect": [100, 100, 200, 100]})).unwrap();
    if !selected {
        s.execute("edit.deselect", &json!({})).unwrap();
    }
    s
}

fn harness(session: Session, files: Arc<ScriptedFiles>) -> Harness<'static, SlideApp> {
    crate::test_harness::harness_with(session, Services::default(), Harness::builder().with_size(vec2(1200.0, 800.0)), move |p| {
        p.host = p.host.clone().with_files(files)
    })
}

/// Right-clicking a shape offers Save as Picture…, which asks where to save with a PNG name
/// and writes the shape alone, not the slide.
#[test]
fn right_click_save_as_picture_writes_the_shape() {
    let files = Arc::new(ScriptedFiles::new().saving_suggested());
    let mut h = harness(deck(false), files.clone());
    h.run_steps(3);
    let p = h.state().canvas_view.to_screen(Point::new(200.0, 150.0));
    h.event(Event::PointerMoved(p));
    h.step();
    for pressed in [true, false] {
        h.event(Event::PointerButton { pos: p, button: egui::PointerButton::Secondary, pressed, modifiers: Modifiers::NONE });
        h.step();
    }
    h.run_steps(3);
    h.get_by_label("Save as Picture…").click();
    h.run_steps(3);
    let suggested: Vec<String> = files.requests().into_iter().filter_map(|r| r.file_name).collect();
    assert_eq!(suggested, ["Picture.png"]);
    let img = deckcraft_render::decode_image(&files.file(Path::new("Picture.png")).unwrap()).unwrap();
    // 200 × 100 pt plus the 8 pt margin on each side, at 2 px per pt.
    assert_eq!((img.width(), img.height()), (432, 232));
}

/// The type of the name chosen in the picker decides the picture's: a .jpg has no
/// transparency, so the corner around the shape is white, not see-through.
#[test]
fn the_chosen_name_decides_the_picture_type() {
    let files = Arc::new(ScriptedFiles::answering([Picked::Saved { path: "shape.jpg".into(), file_type: None }]));
    let mut h = harness(deck(true), files.clone());
    assert!(h.state_mut().run("app.saveAsPictureDialog", json!({})).is_ok());
    let bytes = files.file(Path::new("shape.jpg")).unwrap();
    assert!(bytes.starts_with(&[0xFF, 0xD8]), "a JPEG file");
    let img = deckcraft_render::decode_image(&bytes).unwrap();
    assert_eq!(img.get_pixel(1, 1).0[3], 255);
}

/// In the browser the PNG is handed over as a download; a download the browser refused is an
/// error, not an Ok as if it had saved.
#[test]
fn save_as_picture_in_the_browser_reports_a_download_that_did_not_happen() {
    let files = Arc::new(ScriptedFiles::new().in_browser().saving_suggested());
    let mut h = harness(deck(true), files.clone());
    assert!(h.state_mut().run("app.saveAsPictureDialog", json!({})).is_ok());
    assert!(files.file(Path::new("Picture.png")).is_some());

    let files = Arc::new(ScriptedFiles::answering([Picked::Failed("blob failed".into())]).in_browser());
    let mut h = harness(deck(true), files);
    let err = h.state_mut().run("app.saveAsPictureDialog", json!({})).unwrap_err();
    assert!(err.contains("blob failed"), "{err}");
}
