//! A presentation that was never saved is saved as PowerPoint (.pptx) by default, as PowerPoint
//! does; an opened .deckcraft file keeps its own format (port of storytold/deckcraft#388, UI part).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::cell::RefCell;
use std::rc::Rc;

use serde_json::json;

use deckcraft_engine::Session;
use deckcraft_ui_egui::{Services, SlideApp};

/// An app whose save picker records each suggested name and accepts it in `dir`.
fn app(dir: &std::path::Path) -> (SlideApp, Rc<RefCell<Vec<String>>>) {
    std::fs::create_dir_all(dir).unwrap();
    let suggested: Rc<RefCell<Vec<String>>> = Rc::default();
    let log = suggested.clone();
    let out = dir.to_path_buf();
    let services = Services {
        pick_save: Some(Box::new(move |name: &str| {
            log.borrow_mut().push(name.to_string());
            Some(out.join(name).to_string_lossy().into_owned())
        })),
        ..Default::default()
    };
    (SlideApp::new(Session::with_new(), services), suggested)
}

fn tmp(tag: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("save_new_as_pptx_{tag}_{}", std::process::id()))
}

#[test]
fn saving_a_new_presentation_suggests_and_writes_pptx() {
    let dir = tmp("save");
    let (mut app, suggested) = app(&dir);
    let title = app.session.active().unwrap().title();
    app.save();
    let name = format!("{title}.pptx");
    assert_eq!(*suggested.borrow(), std::slice::from_ref(&name));
    let bytes = std::fs::read(dir.join(&name)).unwrap();
    assert!(bytes.windows(20).any(|w| w == b"ppt/presentation.xml"), "Save writes a PowerPoint package");
    let expected = dir.join(&name).to_string_lossy().into_owned();
    assert_eq!(app.session.active().unwrap().path.clone(), Some(expected));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn save_as_command_suggests_pptx() {
    let dir = tmp("saveas");
    let (mut app, suggested) = app(&dir);
    let title = app.session.active().unwrap().title();
    app.run("app.saveAsDialog", json!({})).unwrap();
    assert_eq!(*suggested.borrow(), [format!("{title}.pptx")]);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn an_explicit_deckcraft_save_as_still_writes_deckcraft() {
    let dir = tmp("native");
    let (mut app, suggested) = app(&dir);
    let title = app.session.active().unwrap().title();
    app.save_as_dialog("deckcraft");
    let name = format!("{title}.deckcraft");
    assert_eq!(*suggested.borrow(), std::slice::from_ref(&name));
    let bytes = std::fs::read(dir.join(&name)).unwrap();
    assert!(!bytes.windows(20).any(|w| w == b"ppt/presentation.xml"), ".deckcraft is the native format, not a .pptx");
    // Save again goes back to the same .deckcraft file without asking.
    app.session.execute("slide.new", &json!({})).unwrap();
    app.save();
    assert_eq!(suggested.borrow().len(), 1);
    std::fs::remove_dir_all(&dir).ok();
}
