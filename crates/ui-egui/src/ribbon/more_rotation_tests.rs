//! Rotate menus end with "More Rotation Options…", which opens Size and Position at the
//! selection's rotation, like PowerPoint's Arrange › Rotate › More Rotation Options.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use deckcraft_engine::Session;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;

use crate::{Services, SlideApp};

/// One rectangle, rotated right 90°, selected on a blank slide, with the Shape Format tab shown.
fn harness() -> Harness<'static, SlideApp> {
    let mut s = Session::with_new();
    s.execute("slide.new", &json!({"layout": "blank"})).unwrap();
    let id = s.execute("shape.insert", &json!({"preset": "rect", "rect": [100.0, 100.0, 80.0, 60.0]})).unwrap()["id"].as_u64().unwrap();
    s.execute("selection.select", &json!({"ids": [id]})).unwrap();
    s.execute("arrange.rotateRight", &json!({})).unwrap();
    let mut app = SlideApp::new(s, Services::default());
    app.ui.tab = "Shape Format".into();
    let mut h = Harness::builder().with_context_setup(crate::framework::install_headless).with_size(egui::vec2(1800.0, 900.0)).build_ui_state(
        |ui, app: &mut SlideApp| {
            app.logic(ui.ctx());
            app.ui(ui);
        },
        app,
    );
    h.run_steps(3);
    h
}

#[test]
fn rotate_options_lists_more_rotation_options_last() {
    let mut h = harness();
    h.get_by_role_and_label(Role::Button, "Rotate options").click();
    h.run_steps(3);
    let flip = h.get_by_label("Flip Horizontal").rect();
    let more = h.query_by_label("More Rotation Options…").expect("the Rotate menu offers More Rotation Options…").rect();
    assert!(more.min.y > flip.min.y, "More Rotation Options… comes after Flip Horizontal: {more:?} vs {flip:?}");
}

#[test]
fn more_rotation_options_opens_size_and_position_at_the_rotation() {
    let mut h = harness();
    h.get_by_role_and_label(Role::Button, "Rotate options").click();
    h.run_steps(3);
    h.get_by_label("More Rotation Options…").click();
    h.run_steps(3);
    let dlg = h.state().dialog.as_ref().expect("a dialog opens");
    assert_eq!(dlg.id, "sizePosition");
    assert_eq!(dlg.fields.get("rot").map(String::as_str), Some("90"));
}
