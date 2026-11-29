//! Insert › Object opens Insert Object; OK inserts the chosen file as an icon, and a file that
//! can't be embedded keeps the dialog open with the reason in the status bar.

use deckcraft_engine::Session;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

use crate::{Services, SlideApp};

fn harness() -> Harness<'static, SlideApp> {
    let mut app = SlideApp::new(Session::with_new(), Services::default());
    app.ui.tab = "Insert".into();
    let mut h = Harness::builder().with_context_setup(crate::framework::install_headless).with_size(egui::vec2(1800.0, 1100.0)).build_ui_state(
        |ui, app: &mut SlideApp| {
            app.logic(ui.ctx());
            app.ui(ui);
        },
        app,
    );
    h.run_steps(3);
    h
}

fn shape_count(h: &Harness<'_, SlideApp>) -> usize {
    let d = h.state().session.active().unwrap();
    d.doc.slides[d.selection.slide].shapes.len()
}

fn open_dialog(h: &mut Harness<'_, SlideApp>) {
    h.get_by_label("Object").click();
    h.run_steps(3);
    assert_eq!(h.state().dialog.as_ref().map(|d| d.id.as_str()), Some("insertObject"));
    let _ = h.get_by_label("Browse…");
    // The ribbon also has a Link button: the dialog's Link is the check box.
    assert!(h.query_all_by_label("Link").any(|n| n.accesskit_node().role() == egui::accesskit::Role::CheckBox), "Link check box");
    let icon = h.get_by_label("Display as icon");
    assert!(icon.accesskit_node().is_disabled(), "Display as icon is always on");
}

/// A minimal zip: the local-file-header signature is all the command checks.
fn zip_bytes() -> Vec<u8> {
    let mut b = b"PK\x03\x04".to_vec();
    b.extend_from_slice(&[0; 26]);
    b
}

#[test]
fn ok_inserts_the_file_as_an_object() {
    let dir = std::env::temp_dir().join(format!("deckcraft-ui-insert-object-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("Budget.xlsx");
    std::fs::write(&path, zip_bytes()).unwrap();
    let mut h = harness();
    let before = shape_count(&h);
    open_dialog(&mut h);
    h.state_mut().dialog.as_mut().unwrap().fields.insert("path".into(), path.to_string_lossy().into_owned());
    h.get_by_label("OK").click();
    h.run_steps(2);
    assert!(h.state().dialog.is_none(), "status: {:?}", h.state().status);
    assert!(shape_count(&h) > before);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_unsupported_file_keeps_the_dialog_open() {
    let dir = std::env::temp_dir().join(format!("deckcraft-ui-insert-object-bad-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("notes.pdf");
    std::fs::write(&path, b"%PDF-1.4").unwrap();
    let mut h = harness();
    let before = shape_count(&h);
    open_dialog(&mut h);
    h.state_mut().dialog.as_mut().unwrap().fields.insert("path".into(), path.to_string_lossy().into_owned());
    h.get_by_label("OK").click();
    h.run_steps(2);
    assert!(h.state().dialog.is_some());
    assert_eq!(shape_count(&h), before);
    let _ = std::fs::remove_dir_all(&dir);
}
