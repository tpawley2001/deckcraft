//! Home > Paragraph shows Right-to-Left and Left-to-Right paragraph direction buttons, as PowerPoint
//! does (port of storytold/deckcraft#1428), and `format.state` reports the paragraph direction.

use deckcraft_engine::Session;
use deckcraft_ui_egui::{Services, SlideApp};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;

fn session() -> Session {
    let mut s = Session::with_new();
    s.execute("shape.insert", &json!({"preset": "rect", "rect": [80.0, 80.0, 320.0, 80.0], "text": "Hello"})).unwrap();
    let _ = s.execute("text.exit", &json!({}));
    s
}

#[test]
fn format_state_reports_the_paragraph_direction() {
    let mut s = session();
    let st = s.execute("format.state", &json!({})).unwrap();
    assert_eq!(st["rtl"], json!(false), "a new paragraph runs left to right");
    s.execute("format.rtl", &json!({"on": true})).unwrap();
    let st = s.execute("format.state", &json!({})).unwrap();
    assert_eq!(st["rtl"], json!(true));
    s.execute("format.rtl", &json!({"on": false})).unwrap();
    let st = s.execute("format.state", &json!({})).unwrap();
    assert_eq!(st["rtl"], json!(false));
}

fn harness() -> Harness<'static, SlideApp> {
    let app = SlideApp::new(session(), Services::default());
    let mut h = Harness::builder().with_size(egui::vec2(1600.0, 900.0)).with_step_dt(1.0 / 60.0).build_ui_state(
        |ui, app: &mut SlideApp| {
            app.logic(ui.ctx());
            app.ui(ui);
        },
        app,
    );
    h.state_mut().ui.tab = "Home".into();
    h.run_steps(4);
    h
}

fn first_paragraph_rtl(h: &Harness<'_, SlideApp>) -> Option<bool> {
    let st = h.state().session.active().unwrap();
    st.selected_shapes().first().and_then(|sh| sh.text.as_ref()).and_then(|t| t.paragraphs.first()).and_then(|p| p.props.rtl)
}

#[test]
fn the_ribbon_buttons_set_the_paragraph_direction() {
    let mut h = harness();
    h.get_by_role_and_label(Role::Button, "Right-to-Left Text Direction").click();
    h.run_steps(2);
    assert_eq!(first_paragraph_rtl(&h), Some(true));
    h.get_by_role_and_label(Role::Button, "Left-to-Right Text Direction").click();
    h.run_steps(2);
    assert_ne!(first_paragraph_rtl(&h), Some(true), "left to right again");
}
