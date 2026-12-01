//! A presentation that was never saved is saved as PowerPoint (.pptx) by default, as PowerPoint
//! does; an opened .deckcraft file keeps its own format (port of storytold/deckcraft#388, UI part).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::Path;
use std::sync::Arc;

use craft::host::ScriptedFiles;
use serde_json::json;

use crate::{Services, Session, SlideApp};

/// An app whose save picker records each suggested name and accepts it.
fn app() -> (egui_kittest::Harness<'static, SlideApp>, Arc<ScriptedFiles>) {
    let files = Arc::new(ScriptedFiles::new().saving_suggested());
    let installed = files.clone();
    let h = crate::test_harness::harness_with(Session::with_new(), Services::default(), egui_kittest::Harness::builder(), move |platform| {
        platform.host = platform.host.with_files(installed)
    });
    (h, files)
}

fn suggested(got: &ScriptedFiles) -> Vec<String> {
    got.requests().into_iter().map(|r| r.file_name.unwrap_or_default()).collect()
}

#[test]
fn saving_a_new_presentation_suggests_and_writes_pptx() {
    let (mut h, got) = app();
    let app = h.state_mut();
    let title = app.session.active().unwrap().title();
    app.save();
    let name = format!("{title}.pptx");
    assert_eq!(suggested(&got), std::slice::from_ref(&name));
    let bytes = got.file(Path::new(&name)).unwrap();
    assert!(bytes.windows(20).any(|w| w == b"ppt/presentation.xml"), "Save writes a PowerPoint package");
    let expected = Path::new(&name).to_string_lossy().into_owned();
    assert_eq!(app.session.active().unwrap().path.clone(), Some(expected));
}

#[test]
fn save_as_command_suggests_pptx() {
    let (mut h, got) = app();
    let app = h.state_mut();
    let title = app.session.active().unwrap().title();
    app.run("app.saveAsDialog", json!({})).unwrap();
    assert_eq!(suggested(&got), [format!("{title}.pptx")]);
}

#[test]
fn an_explicit_deckcraft_save_as_still_writes_deckcraft() {
    let (mut h, got) = app();
    let app = h.state_mut();
    let title = app.session.active().unwrap().title();
    app.save_as_dialog("deckcraft");
    let name = format!("{title}.deckcraft");
    assert_eq!(suggested(&got), std::slice::from_ref(&name));
    let bytes = got.file(Path::new(&name)).unwrap();
    assert!(!bytes.windows(20).any(|w| w == b"ppt/presentation.xml"), ".deckcraft is the native format, not a .pptx");
    // Save again goes back to the same .deckcraft file without asking.
    app.session.execute("slide.new", &json!({})).unwrap();
    app.save();
    assert_eq!(suggested(&got).len(), 1);
}
