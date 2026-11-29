//! Home › New Slide › Reuse Slides…: the pane lists the slides of the browsed file with their
//! thumbnails; what is inserted is what was listed, and a failed insert keeps the pane open.

use std::cell::RefCell;
use std::rc::Rc;

use deckcraft_engine::Session;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;

use crate::{Services, SlideApp};

fn deck_bytes(titles: &[&str]) -> Vec<u8> {
    let mut s = Session::with_new();
    for t in titles {
        s.execute("slide.new", &json!({"layout": "titleAndContent", "title": t})).unwrap();
    }
    // Drop the new deck's empty first slide, so slide `i` is `titles[i]`.
    s.execute("slide.delete", &json!({"index": 0})).unwrap();
    deckcraft_engine::cmd::file::save_bytes(&s.doc().unwrap().doc, "deckcraft").unwrap()
}

/// An app whose Browse picks `src.deckcraft`, read from the shared `file` bytes.
fn harness(file: &Rc<RefCell<Vec<u8>>>) -> Harness<'static, SlideApp> {
    let mut s = Session::with_new();
    s.execute("slide.new", &json!({"layout": "blank"})).unwrap();
    let f = Rc::clone(file);
    let services = Services {
        pick_open: Some(Box::new(|_| Some("/tmp/src.deckcraft".to_string()))),
        read: Some(Box::new(move |_| Ok(f.borrow().clone()))),
        ..Services::default()
    };
    let app = SlideApp::new(s, services);
    let mut h = Harness::builder()
        .with_context_setup(crate::framework::install_headless)
        .with_size(egui::vec2(1400.0, 900.0))
        .with_step_dt(1.0 / 60.0)
        .build_ui_state(
            |ui, app: &mut SlideApp| {
                app.logic(ui.ctx());
                app.ui(ui);
            },
            app,
        );
    h.run_steps(3);
    h
}

fn titles(h: &Harness<'_, SlideApp>) -> Vec<String> {
    h.state().session.active().unwrap().doc.slides.iter().map(|s| s.title()).collect()
}

/// Open the pane and Browse.
fn open_pane(h: &mut Harness<'_, SlideApp>) {
    h.state_mut().run("app.reuseSlidesDialog", json!({})).unwrap();
    h.run_steps(3);
    assert_eq!(h.state().ui.pane.as_deref(), Some("reuse"));
    h.get_by_label("Browse…").click();
    h.run_steps(3);
    assert!(h.state().reuse_list.is_some(), "Browse lists the file");
}

fn click_row(h: &mut Harness<'_, SlideApp>, label: &str) {
    h.get_by_label(label).click();
    h.run_steps(3);
}

fn pane_open(h: &Harness<'_, SlideApp>) -> bool {
    h.state().ui.pane.as_deref() == Some("reuse") && h.state().reuse_list.is_some()
}

/// Offer a slide the file doesn't have, as row "10  Ghost".
fn add_ghost(h: &mut Harness<'_, SlideApp>) {
    if let Some(l) = h.state_mut().reuse_list.as_mut() {
        l.slides.push((9, "Ghost".to_string()));
    }
}

#[test]
fn inserts_what_was_listed_even_if_the_file_changed_meanwhile() {
    let file = Rc::new(RefCell::new(deck_bytes(&["Alpha", "Beta"])));
    let mut h = harness(&file);
    open_pane(&mut h);
    // Someone replaces the file while the pane is open: slide 0 is now a different one.
    *file.borrow_mut() = deck_bytes(&["Other", "Beta"]);
    click_row(&mut h, "1  Alpha");
    let t = titles(&h);
    assert!(t.iter().any(|x| x == "Alpha"), "{t:?}");
    assert!(!t.iter().any(|x| x == "Other"), "{t:?}");
}

#[test]
fn a_failed_insert_keeps_the_pane_open() {
    let file = Rc::new(RefCell::new(deck_bytes(&["Alpha"])));
    let mut h = harness(&file);
    open_pane(&mut h);
    let before = titles(&h);
    // Offer a slide the file doesn't have, so the insert is refused.
    add_ghost(&mut h);
    h.run_steps(2);
    click_row(&mut h, "10  Ghost");
    assert!(pane_open(&h), "the pane closed on a failed insert");
    assert_eq!(titles(&h), before);
    assert!(h.state().status.as_ref().is_some_and(|(s, _)| s.contains("isn't one of them")), "{:?}", h.state().status);
}

/// Thumbnails drawn so far for the open pane: `(held, rendered ever)`.
fn thumbs(h: &Harness<'_, SlideApp>) -> (usize, u64) {
    h.state().reuse_preview.as_ref().map(|p| (p.textures.thumb_count(), p.textures.thumb_renders())).unwrap_or_default()
}

#[test]
fn each_listed_slide_shows_a_thumbnail_of_the_picked_file() {
    let file = Rc::new(RefCell::new(deck_bytes(&["Alpha", "Beta", "Gamma"])));
    let mut h = harness(&file);
    open_pane(&mut h);
    h.run_steps(6);
    assert_eq!(thumbs(&h), (3, 3));
    // Settled: later frames draw the same textures without rendering again.
    h.run_steps(6);
    assert_eq!(thumbs(&h), (3, 3));
    assert!(h.query_all_by_label("No preview").next().is_none());
}

#[test]
fn the_thumbnails_go_when_another_pane_replaces_it() {
    let file = Rc::new(RefCell::new(deck_bytes(&["Alpha", "Beta"])));
    let mut h = harness(&file);
    open_pane(&mut h);
    h.run_steps(6);
    assert_eq!(thumbs(&h).0, 2);
    h.state_mut().ui.pane = Some("selection".into());
    h.run_steps(1);
    assert!(h.state().reuse_list.is_none());
    assert!(h.state().reuse_preview.is_none(), "the parsed file and its textures are released");
}

#[test]
fn a_slide_that_cannot_be_drawn_keeps_its_title_beside_a_placeholder() {
    let file = Rc::new(RefCell::new(deck_bytes(&["Alpha"])));
    let mut h = harness(&file);
    open_pane(&mut h);
    add_ghost(&mut h);
    h.run_steps(6);
    h.get_by_label("10  Ghost");
    assert_eq!(h.query_all_by_label("No preview").count(), 1);
    assert_eq!(thumbs(&h), (1, 1));
}

#[test]
fn only_the_first_200_slides_get_thumbnails_and_only_rows_in_view_render() {
    let names: Vec<String> = (1..=205).map(|i| format!("S{i}")).collect();
    let file = Rc::new(RefCell::new(deck_bytes(&names.iter().map(String::as_str).collect::<Vec<_>>())));
    let mut h = harness(&file);
    open_pane(&mut h);
    h.run_steps(10);
    assert_eq!(h.query_all_by_label("No preview").count(), 5, "slides 201 to 205 are listed by title only");
    let (_, rendered) = thumbs(&h);
    assert!((1..=20).contains(&rendered), "rendered {rendered} of 205");
}

/// An app whose Browse picks `path` and that has no reader of its own (the engine reads it).
fn path_only_harness(path: &str) -> Harness<'static, SlideApp> {
    let mut s = Session::with_new();
    s.execute("slide.new", &json!({"layout": "blank"})).unwrap();
    let picked = path.to_string();
    let services = Services { pick_open: Some(Box::new(move |_| Some(picked.clone()))), ..Services::default() };
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).with_step_dt(1.0 / 60.0).build_ui_state(
        |ui, app: &mut SlideApp| {
            app.logic(ui.ctx());
            app.ui(ui);
        },
        SlideApp::new(s, services),
    );
    h.run_steps(3);
    h
}

#[test]
fn a_host_without_a_reader_lists_previews_and_inserts_the_same_bytes() {
    let dir = std::env::temp_dir().join(format!("deckcraft-reuse-path-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("src.deckcraft");
    std::fs::write(&path, deck_bytes(&["Alpha", "Beta"])).unwrap();
    let mut h = path_only_harness(path.to_str().unwrap());
    open_pane(&mut h);
    h.run_steps(6);
    assert_eq!(thumbs(&h).0, 2, "each listed slide has a thumbnail");
    // The file changes after it was listed: what is inserted is still what was listed.
    std::fs::write(&path, deck_bytes(&["Changed"])).unwrap();
    h.get_by_label("1  Alpha").click_secondary();
    h.run_steps(3);
    h.get_by_label("Insert All Slides").click();
    h.run_steps(3);
    let t = titles(&h);
    assert!(t.ends_with(&["Alpha".to_string(), "Beta".to_string()]) && !t.contains(&"Changed".to_string()), "{t:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_long_title_wraps_beside_its_thumbnail() {
    let long = "A very long slide title that keeps going ".repeat(6);
    let file = Rc::new(RefCell::new(deck_bytes(&[long.trim()])));
    let mut h = harness(&file);
    open_pane(&mut h);
    h.run_steps(6);
    let row = h.get_by_label_contains("A very long slide title").rect();
    assert!(row.width() <= crate::panels::REUSE_TITLE_W + 1.0, "the title is {} wide", row.width());
    assert!(row.height() > 2.0 * 14.0, "the title wraps onto more lines: {}", row.height());
}
