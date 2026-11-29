//! Slide-show keys from PowerPoint's published lists (storytold/deckcraft#325).

use super::*;

fn deck_with_hidden_second_slide() -> Presentation {
    let mut session = deckcraft_engine::Session::with_new();
    for _ in 0..2 {
        session.execute("slide.new", &serde_json::json!({"layout": "blank"})).unwrap();
    }
    session.execute("slide.hide", &serde_json::json!({"index": 1})).unwrap();
    Presentation::clone(&session.active().unwrap().doc)
}

fn press(show: &mut Show, doc: &Presentation, now: f64, key: egui::Key, modifiers: egui::Modifiers) -> bool {
    keys::handle_keys(show, doc, now, vec![(key, modifiers)], false).0
}

/// H shows the hidden slide that comes next; without one it does nothing.
#[test]
fn h_shows_the_next_hidden_slide() {
    let doc = deck_with_hidden_second_slide();
    let mut show = Show::new(&doc, 0, false, false);
    press(&mut show, &doc, 0.0, egui::Key::H, egui::Modifiers::NONE);
    assert_eq!(show.state.slide, 1);
    press(&mut show, &doc, 0.1, egui::Key::H, egui::Modifiers::NONE);
    assert_eq!(show.state.slide, 1, "slide 3 isn't hidden");
}

/// Ctrl+H hides the pointer although it just moved; Ctrl+A and Ctrl+U bring it back.
#[test]
fn ctrl_h_hides_the_pointer_until_ctrl_a_or_u() {
    let doc = deck_with_hidden_second_slide();
    let mut show = Show::new(&doc, 0, false, false);
    show.last_move = 10.0;
    assert!(!show.hides_idle_cursor(10.5));
    press(&mut show, &doc, 10.5, egui::Key::H, egui::Modifiers::COMMAND);
    assert!(show.hides_idle_cursor(10.5));
    assert_eq!(show.state.slide, 0, "Ctrl+H isn't H");
    press(&mut show, &doc, 10.6, egui::Key::A, egui::Modifiers::COMMAND);
    assert!(!show.hides_idle_cursor(10.6));
    press(&mut show, &doc, 10.7, egui::Key::I, egui::Modifiers::COMMAND);
    assert!(show.hides_idle_cursor(10.7), "Cmd+I on a Mac");
    press(&mut show, &doc, 10.8, egui::Key::U, egui::Modifiers::COMMAND);
    assert!(!show.hides_idle_cursor(10.8));
}

/// Cmd+. ends the show; . alone blacks the screen and keeps it going.
#[test]
fn cmd_period_ends_the_show() {
    let doc = deck_with_hidden_second_slide();
    let mut show = Show::new(&doc, 0, false, false);
    assert!(press(&mut show, &doc, 0.0, egui::Key::Period, egui::Modifiers::NONE));
    assert_eq!(show.blank, Some(Color32::BLACK));
    assert!(!press(&mut show, &doc, 0.1, egui::Key::Period, egui::Modifiers::COMMAND));
}
