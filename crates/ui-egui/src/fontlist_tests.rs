//! Home › Font: the list shows each family in its own typeface and still applies the font picked.

use deckcraft_engine::Session;
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use serde_json::json;

use crate::Services;

#[test]
fn font_dropdown_on_ribbon_opens_and_selects_font() {
    let mut session = Session::with_new();
    let res = session.execute("shape.insert", &json!({"preset": "rect", "rect": [50, 50, 200, 100], "text": "Testing Font"})).unwrap();
    let id = res["id"].as_u64().unwrap();
    session.execute("edit.select", &json!({"ids": [id]})).unwrap();

    let mut harness = crate::test_harness::harness_with(
        session,
        Services::default(),
        egui_kittest::Harness::builder().with_size(egui::vec2(1200.0, 800.0)),
        |_| {},
    );
    harness.run_steps(2);

    harness.get_by_role_and_label(Role::ComboBox, "Font").click();
    harness.run_steps(2);

    // The row and its name both carry the label; the first is the row.
    harness.query_all_by_label("Inter (Headings)").next().expect("the theme heading font row").click();
    harness.run_steps(2);

    let cur_font = harness.state_mut().session.execute("format.state", &json!({})).unwrap()["font"].as_str().unwrap().to_string();
    assert_eq!(cur_font, "Inter");
}
