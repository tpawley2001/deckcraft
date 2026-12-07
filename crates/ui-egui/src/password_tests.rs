//! Opening a password-protected deck (#435): the prompt, a rejected password that stays under the
//! field, the deck opening with its password and the save caveat, and a legacy `.ppt` that must not
//! be mistaken for an encrypted package.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use craft::host::ScriptedFiles;
use craft::ui::runtime::env::WindowKey;
use deckcraft_engine::Session;
use egui_kittest::Harness;
use serde_json::{Value, json};

use crate::{Services, SlideApp};

/// An encrypted package from `crates/pptx/tests/fixtures` (see its `make.py`).
const ENCRYPTED: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../pptx/tests/fixtures/standard-aes128-sha1.pptx");
/// The password that fixture was encrypted with.
const PASSWORD: &str = "DeckCraft-Test-Passw0rd!";

fn harness() -> Harness<'static, SlideApp> {
    let bytes = std::fs::read(ENCRYPTED).expect("the encrypted fixture");
    let files = Arc::new(ScriptedFiles::new().with_file(ENCRYPTED, bytes));
    let mut h = crate::test_harness::harness_with(
        Session::new(),
        Services::default(),
        Harness::builder().with_size(egui::vec2(1200.0, 800.0)).with_step_dt(1.0 / 60.0),
        move |p| p.host = p.host.clone().with_files(files),
    );
    h.run_steps(2);
    h
}

/// The open Password prompt's fields, if it is up.
fn prompt(h: &Harness<'static, SlideApp>) -> Option<Value> {
    let open = crate::dialogs::inspect(&h.ctx);
    open.as_array()?.iter().find(|d| d["key"] == "password").map(|d| d["fields"].clone())
}

/// The texts of the notices posted to the main window.
fn notices(h: &Harness<'static, SlideApp>) -> Vec<String> {
    // This tree's notices carry their text as the card's title; the message holds any detail.
    craft::ui::runtime::toast::cards(&h.ctx, &WindowKey::main())
        .iter()
        .map(|c| {
            let title = c.toast.title.as_ref().map(|t| t.as_str().to_string()).unwrap_or_default();
            [title, c.toast.message.as_str().to_string()].join(" ").trim().to_string()
        })
        .filter(|t| !t.is_empty())
        .collect()
}

/// Run passes until the background read finishes: the derivation can take a while on a slow machine.
fn finish_opening(h: &mut Harness<'static, SlideApp>) {
    for _ in 0..500 {
        h.run_steps(1);
        if h.state().opening.is_none() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(h.state().opening.is_none(), "the background read finished");
    h.run_steps(2);
}

/// A locked deck cannot open unprompted, so the prompt is the message — not a status-bar error, and
/// not a document.
#[test]
fn opening_a_locked_deck_asks_for_the_password() {
    let mut h = harness();
    assert!(h.state_mut().open_path(ENCRYPTED).is_err(), "an encrypted deck cannot open unprompted");
    h.run_steps(2);

    let d = prompt(&h).expect("the password dialog is open");
    assert_eq!(d.get("path").and_then(Value::as_str), Some(ENCRYPTED));
    assert_eq!(d.get("name").and_then(Value::as_str), Some(ENCRYPTED));
    assert!(h.state().session.documents().is_empty(), "nothing is opened yet");
    assert!(h.state().status.is_none(), "asking for a password is not an error to report");
}

/// A rejected password keeps the prompt and explains itself under the field, with the text typed.
#[test]
fn the_wrong_password_is_explained_in_the_dialog() {
    let mut h = harness();
    assert!(h.state_mut().open_path(ENCRYPTED).is_err());
    h.run_steps(2);

    let err = h.state_mut().run("file.open", json!({"path": ENCRYPTED, "password": "nope"})).unwrap_err();
    h.run_steps(2);
    let d = prompt(&h).expect("the dialog stays open after a bad password");
    assert_eq!(d.get("error").and_then(Value::as_str), Some("Incorrect password. Please try again."), "{err}");
    assert_eq!(d.get("password").and_then(Value::as_str), Some("nope"), "the typed text is kept");
    assert!(h.state().status.is_none(), "the message belongs under the field, not in the status bar");
    assert!(h.state().session.documents().is_empty(), "a wrong password opens nothing");
}

/// The right password opens the deck with no file to save over, and warns that saving needs a new
/// name.
#[test]
fn the_right_password_opens_the_deck_and_warns_about_saving() {
    let mut h = harness();
    assert!(h.state_mut().open_path(ENCRYPTED).is_err());
    h.run_steps(2);

    h.state_mut().run("file.open", json!({"path": ENCRYPTED, "password": PASSWORD})).unwrap();
    h.run_steps(2);
    assert!(prompt(&h).is_none(), "the dialog closes once the deck opens");
    // Save asks for a new name and keeps the password: the user is told before they save.
    assert!(notices(&h).iter().any(|t| t.contains("keeps the password")), "{:?}", notices(&h));
    let doc = h.state().session.active().expect("the deck opened");
    assert_eq!(doc.doc.slides.len(), 3);
    assert_eq!(doc.doc.slides[0].title(), "Encrypted fixture");
    // No path: Save must ask for a name rather than write an unencrypted package over the
    // protected original.
    assert_eq!(doc.path, None, "an encrypted source is not a save target");
    assert_eq!(doc.title, "standard-aes128-sha1");
    assert_eq!(h.state_mut().run("file.save", json!({})).unwrap(), json!({"needsPath": true}));
}

/// An OLE compound file that is neither a `.ppt` nor an encrypted package reports its own reason
/// instead of asking for a password.
#[test]
fn a_legacy_compound_file_is_not_mistaken_for_an_encrypted_deck() {
    let mut h = harness();
    let mut bytes = vec![0xD0u8, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
    bytes.resize(4096, 0);
    let data = deckcraft_engine::cmd::base64_encode(&bytes);
    h.state_mut().run("file.openBytes", json!({"name": "lecture.ppt", "data": data})).expect_err("an unreadable compound file");
    h.run_steps(2);
    assert!(prompt(&h).is_none(), "it must not prompt for a password");
    let (msg, _) = h.state().status.clone().expect("the failure is reported");
    assert!(msg.contains("legacy binary PowerPoint"), "{msg}");
}

/// The dialog itself starts the read in the background: OK closes the prompt and leaves a read on
/// the queue, and a rejection brings the prompt back with the text the user typed.
#[test]
fn the_dialog_opens_in_the_background_and_restores_the_typed_password() {
    use egui::accesskit::Role;
    use egui_kittest::kittest::Queryable;

    let mut h = harness();
    assert!(h.state_mut().open_path(ENCRYPTED).is_err());
    h.run_steps(2);
    // A masked field is a `PasswordInput` to accessibility, not a `TextInput`. The labelled node is
    // the field; the editor inside it is a second, unnamed `PasswordInput`.
    h.get_by_role_and_label(Role::PasswordInput, "Password").focus();
    h.run_steps(1);
    h.get_by_role_and_label(Role::PasswordInput, "Password").type_text("nope");
    h.run_steps(2);
    let typed = prompt(&h).and_then(|d| d.get("password").and_then(Value::as_str).map(str::to_string));
    assert_eq!(typed.as_deref(), Some("nope"), "the dialog's field took the typed password");
    h.get_by_label("OK").click();
    h.run_steps(2);
    // The click handed the read to the queue and closed the prompt: the frame was not blocked by
    // a 100,000-round key derivation.
    assert!(prompt(&h).is_none(), "the prompt closes while the read runs");

    finish_opening(&mut h);
    let d = prompt(&h).expect("a rejected password brings the prompt back");
    assert_eq!(d.get("password").and_then(Value::as_str), Some("nope"), "the typed text is still there");
    assert_eq!(d.get("error").and_then(Value::as_str), Some("Incorrect password. Please try again."));
    assert!(h.state().status.is_none(), "the reason belongs under the field");
    assert!(h.state().session.documents().is_empty(), "a wrong password opens nothing");
}

/// A locked deck opened in the background (the File tab and the recent list) comes back as the
/// prompt — never as a bare error — and the retry with the right password opens it.
#[test]
fn a_locked_deck_opened_in_the_background_asks_for_the_password() {
    let mut h = harness();
    h.state_mut().open_path_in_background(ENCRYPTED);
    assert!(h.state().opening.is_some(), "the read runs on the queue");
    finish_opening(&mut h);
    let d = prompt(&h).expect("the prompt is up");
    assert_eq!(d.get("name").and_then(Value::as_str), Some(ENCRYPTED));
    assert!(h.state().status.is_none(), "a locked file is a question, not an error to report");
    assert!(notices(&h).is_empty(), "nor a notice: {:?}", notices(&h));
    assert!(h.state().session.documents().is_empty(), "nothing is opened yet");

    // The retry with the right password opens the deck, with no path to save over, and warns.
    h.state_mut().open_path_with_password_in_background(ENCRYPTED, PASSWORD);
    finish_opening(&mut h);
    assert!(prompt(&h).is_none(), "the prompt is dismissed");
    let doc = h.state().session.active().expect("the deck opened");
    assert_eq!(doc.doc.slides.len(), 3);
    assert_eq!(doc.path, None);
    assert!(notices(&h).iter().any(|t| t.contains("keeps the password")), "{:?}", notices(&h));
}

/// A protected deck dropped as bytes retries on the queue with the bytes it came with.
#[test]
fn a_bytes_open_retries_with_its_data() {
    let mut h = harness();
    let data = deckcraft_engine::cmd::base64_encode(&std::fs::read(ENCRYPTED).unwrap());
    assert!(h.state_mut().run("file.openBytes", json!({"name": "secret.pptx", "data": data})).is_err());
    h.run_steps(2);
    let d = prompt(&h).expect("the prompt is up");
    assert_eq!(d.get("data").and_then(Value::as_str), Some(data.as_str()));
    assert!(h.state().status.is_none());

    let bytes = deckcraft_engine::cmd::base64_decode(&data).unwrap();
    h.state_mut().open_bytes_with_password_in_background("secret.pptx", &bytes, PASSWORD);
    finish_opening(&mut h);
    assert!(prompt(&h).is_none(), "the prompt is dismissed");
    let doc = h.state().session.active().expect("the deck opened");
    assert_eq!(doc.doc.slides.len(), 3);
    assert_eq!(doc.path, None, "data has no file to save back to");
}

/// File › Info › Encrypt with Password opens its dialog; two different entries are refused with
/// the reason, and matching ones protect the deck.
#[test]
fn encrypt_with_password_opens_its_dialog_and_refuses_a_mismatch() {
    let mut h = harness();
    h.state_mut().run("file.new", json!({})).unwrap();
    h.state_mut().run("file.encryptWithPassword", json!({})).unwrap();
    h.run_steps(2);
    assert!(crate::dialogs::open_keys(&h.ctx).iter().any(|key| key == "encryptPassword"), "the dialog is up");
    let err = h.state_mut().run("file.encryptWithPassword", json!({"password": "one", "confirm": "two"})).unwrap_err();
    assert!(err.contains("The passwords don't match"), "{err}");
    assert!(h.state().session.active().unwrap().password.is_none());
    h.state_mut().run("file.encryptWithPassword", json!({"password": "one", "confirm": "one"})).unwrap();
    assert!(h.state().session.active().unwrap().password.is_some());
}
