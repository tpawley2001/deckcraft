//! Save As, Change File Type and Export offer PowerPoint's Open XML variants: Macro-Enabled
//! Presentation (`.pptm`), Template (`.potx`), Macro-Enabled Template (`.potm`), Show (`.ppsx`)
//! and Macro-Enabled Show (`.ppsm`), as PowerPoint's Save As type list does.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::Path;
use std::sync::Arc;

use craft::host::ScriptedFiles;
use serde_json::json;

use super::{Services, SlideApp};
use crate::Session;
use crate::backstage::SAVE_TYPES;

/// (id, label) of the five variants, in PowerPoint's order.
const VARIANTS: [(&str, &str); 5] = [
    ("pptm", "PowerPoint Macro-Enabled Presentation (*.pptm)"),
    ("potx", "PowerPoint Template (*.potx)"),
    ("potm", "PowerPoint Macro-Enabled Template (*.potm)"),
    ("ppsx", "PowerPoint Show (*.ppsx)"),
    ("ppsm", "PowerPoint Macro-Enabled Show (*.ppsm)"),
];

#[test]
fn save_as_ooxml_variants_are_listed_after_pptx_in_powerpoints_order() {
    assert_eq!(SAVE_TYPES[0].0, "pptx", "PowerPoint Presentation stays the default");
    for (i, (id, label)) in VARIANTS.iter().enumerate() {
        let row = SAVE_TYPES.get(i + 1).unwrap_or_else(|| panic!("no SAVE_TYPES row {}", i + 1));
        assert_eq!((row.0, row.1), (*id, *label), "SAVE_TYPES row {}", i + 1);
        assert!(!row.2.is_empty(), "{id} has a detail line");
    }
}

/// The app on a file service that answers every Save with the suggested name, on the web
/// (`browser`: a download) or the desktop (a save picker).
fn scripted(browser: bool) -> (egui_kittest::Harness<'static, SlideApp>, Arc<ScriptedFiles>) {
    let files = ScriptedFiles::new().saving_suggested();
    let files = Arc::new(if browser { files.in_browser() } else { files });
    let installed = files.clone();
    let h = crate::test_harness::harness_with(Session::with_new(), Services::default(), egui_kittest::Harness::builder(), move |platform| {
        platform.host = platform.host.with_files(installed)
    });
    (h, files)
}

#[test]
fn save_as_ooxml_variants_download_under_their_own_extension_on_the_web() {
    let (mut h, got) = scripted(true);
    let app = h.state_mut();
    let title = app.session.active().unwrap().title();
    assert!(app.export_as("pptx", json!({})));
    for (id, _) in VARIANTS {
        assert!(app.export_as(id, json!({})), "export_as({id}) hands over a file");
    }
    let names: Vec<String> = got.requests().into_iter().map(|r| r.file_name.unwrap_or_default()).collect();
    assert_eq!(names.len(), 1 + VARIANTS.len());
    let pptx = got.file(Path::new(&names[0])).unwrap();
    for (i, (id, _)) in VARIANTS.iter().enumerate() {
        let name = &names[i + 1];
        assert_eq!(name, &format!("{title}.{id}"));
        let bytes = got.file(Path::new(name)).unwrap_or_else(|| panic!("{name} handed over"));
        assert!(bytes.starts_with(b"PK"), "{id} is a zip package");
        assert_ne!(bytes, pptx, "{id} is not written as a plain .pptx (its main content type differs)");
        deckcraft_engine::cmd::file::open_presentation(name, &bytes).unwrap_or_else(|e| panic!("{id} reopens: {e}"));
    }
}

#[test]
fn save_as_ooxml_variants_suggest_and_write_their_own_extension_on_the_desktop() {
    let (mut h, got) = scripted(false);
    let app = h.state_mut();
    let title = app.session.active().unwrap().title();
    for (id, _) in VARIANTS {
        assert!(app.export_as(id, json!({})), "export_as({id}) writes a file");
    }
    let suggested: Vec<String> = got.requests().into_iter().map(|r| r.file_name.unwrap_or_default()).collect();
    for (i, (id, _)) in VARIANTS.iter().enumerate() {
        let name = format!("{title}.{id}");
        assert_eq!(suggested[i], name);
        let bytes = got.file(Path::new(&name)).unwrap_or_else(|| panic!("{name} written"));
        assert!(bytes.starts_with(b"PK"), "{id} is a zip package");
    }
}
