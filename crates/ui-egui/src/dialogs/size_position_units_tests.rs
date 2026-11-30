//! #2010: the Size and Position dialog follows the measurement unit chosen in Preferences
//! instead of always showing and taking inches.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;

use deckcraft_geom::Unit;

use crate::{Services, Session, SlideApp};

/// A blank slide with one 2" x 1.5" rectangle at (1", 0.5"), selected, and Size and Position open.
fn dialog_harness(units: Unit) -> Harness<'static, SlideApp> {
    let mut s = Session::with_new();
    s.execute("slide.new", &json!({"layout": "blank"})).unwrap();
    let id = s.execute("shape.insert", &json!({"preset": "rect", "rect": [72.0, 36.0, 144.0, 108.0]})).unwrap()["id"].as_u64().unwrap();
    s.execute("edit.select", &json!({"ids": [id]})).unwrap();
    s.prefs.units = units;
    let mut h = crate::test_harness::harness_with(
        s,
        Services::default(),
        Harness::builder().with_size(egui::vec2(1400.0, 900.0)).with_step_dt(1.0 / 60.0),
        |_| {},
    );
    h.run_steps(2);
    h.state_mut().run("shape.sizePosition", json!({})).unwrap();
    h.run_steps(3);
    h
}

fn selected_xfrm(app: &SlideApp) -> deckcraft_geom::Xfrm {
    let st = app.session.active().unwrap();
    let sh = st.shape(*st.selection.shapes.first().unwrap()).unwrap();
    deckcraft_engine::cmd::xfrm_of(&st.doc, &st.selection, sh)
}

/// What the field named `label` shows.
fn shown(h: &Harness<'_, SlideApp>, label: &str) -> String {
    h.get_by_label(label).accesskit_node().value().unwrap_or_default().to_string()
}

#[test]
fn size_and_position_dialog_shows_and_takes_centimetres() {
    let mut h = dialog_harness(Unit::Centimeters);
    // 108 pt = 3.81 cm, 144 pt = 5.08 cm, 72 pt = 2.54 cm, 36 pt = 1.27 cm.
    let values = ["Height", "Width", "Horizontal", "Vertical"].map(|label| shown(&h, label));
    assert_eq!(values, ["3.81 cm", "5.08 cm", "2.54 cm", "1.27 cm"].map(String::from));
    assert!(!values.iter().any(|v| v.contains("in")), "{values:?}");
    // Typing 2.54 into Width makes the shape one inch wide, not 2.54 inches.
    h.get_by_label("Width").click();
    h.run_steps(2);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.run_steps(1);
    h.get_by_label("Width").type_text("2.54");
    h.run_steps(1);
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert!(crate::dialogs::open_keys(&h.ctx).is_empty());
    let x = selected_xfrm(h.state());
    assert!((x.w - 72.0).abs() < 1e-6, "{x:?}");
    assert!((x.h - 108.0).abs() < 1e-6 && (x.x - 72.0).abs() < 1e-6 && (x.y - 36.0).abs() < 1e-6, "{x:?}");
}

#[test]
fn size_and_position_dialog_keeps_inches_by_default() {
    let h = dialog_harness(Unit::Inches);
    assert_eq!([shown(&h, "Width"), shown(&h, "Height")], ["2\"".to_string(), "1.5\"".to_string()]);
}
