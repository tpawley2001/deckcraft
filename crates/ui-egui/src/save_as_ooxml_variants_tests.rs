//! Save As, Change File Type and Export offer PowerPoint's Open XML variants: Macro-Enabled
//! Presentation (`.pptm`), Template (`.potx`), Macro-Enabled Template (`.potm`), Show (`.ppsx`)
//! and Macro-Enabled Show (`.ppsm`), as PowerPoint's Save As type list does.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::cell::RefCell;
use std::rc::Rc;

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

#[test]
fn save_as_ooxml_variants_download_under_their_own_extension_on_the_web() {
    let got: Rc<RefCell<Vec<(String, Vec<u8>)>>> = Rc::default();
    let log = got.clone();
    let services = Services {
        download: Some(Box::new(move |name: &str, b: &[u8]| log.borrow_mut().push((name.to_string(), b.to_vec())))),
        ..Default::default()
    };
    let mut app = SlideApp::new(Session::with_new(), services);
    let title = app.session.active().unwrap().title();
    assert!(app.export_as("pptx", json!({})));
    for (id, _) in VARIANTS {
        assert!(app.export_as(id, json!({})), "export_as({id}) hands over a file");
    }
    let got = got.borrow();
    assert_eq!(got.len(), 1 + VARIANTS.len());
    let pptx = &got[0].1;
    for (i, (id, _)) in VARIANTS.iter().enumerate() {
        let (name, bytes) = &got[i + 1];
        assert_eq!(name, &format!("{title}.{id}"));
        assert!(bytes.starts_with(b"PK"), "{id} is a zip package");
        assert_ne!(bytes, pptx, "{id} is not written as a plain .pptx (its main content type differs)");
        deckcraft_engine::cmd::file::open_presentation(name, bytes).unwrap_or_else(|e| panic!("{id} reopens: {e}"));
    }
}

#[test]
fn save_as_ooxml_variants_suggest_and_write_their_own_extension_on_the_desktop() {
    let dir = std::env::temp_dir().join(format!("save_as_ooxml_variants_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let suggested: Rc<RefCell<Vec<String>>> = Rc::default();
    let log = suggested.clone();
    let out = dir.clone();
    let services = Services {
        pick_save: Some(Box::new(move |name: &str| {
            log.borrow_mut().push(name.to_string());
            Some(out.join(name).to_string_lossy().into_owned())
        })),
        ..Default::default()
    };
    let mut app = SlideApp::new(Session::with_new(), services);
    let title = app.session.active().unwrap().title();
    for (id, _) in VARIANTS {
        assert!(app.export_as(id, json!({})), "export_as({id}) writes a file");
    }
    let suggested = suggested.borrow();
    for (i, (id, _)) in VARIANTS.iter().enumerate() {
        let name = format!("{title}.{id}");
        assert_eq!(suggested[i], name);
        let bytes = std::fs::read(dir.join(&name)).unwrap_or_else(|e| panic!("{name} written: {e}"));
        assert!(bytes.starts_with(b"PK"), "{id} is a zip package");
    }
    std::fs::remove_dir_all(&dir).ok();
}
