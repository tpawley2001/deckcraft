//! Home › New Slide › Reuse Slides opens a docked pane: Browse lists a presentation's slides,
//! clicking one inserts it after the current slide at once, and the pane stays open.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use deckcraft_engine::Session;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;

use crate::{Services, SlideApp};

/// A deck whose slide `i` is titled `titles[i]`.
fn deck_bytes(titles: &[&str]) -> Vec<u8> {
    let mut s = Session::with_new();
    for t in titles {
        s.execute("slide.new", &json!({"layout": "titleAndContent", "title": t})).unwrap();
    }
    s.execute("slide.delete", &json!({"index": 0})).unwrap();
    deckcraft_engine::cmd::file::save_bytes(&s.doc().unwrap().doc, "deckcraft").unwrap()
}

struct Rig {
    h: Harness<'static, SlideApp>,
    file: Rc<RefCell<Vec<u8>>>,
    reads: Rc<Cell<usize>>,
}

/// A two-slide target deck on slide 0, whose picker returns `src.deckcraft` (the `file` bytes).
fn rig(titles: &[&str]) -> Rig {
    let file = Rc::new(RefCell::new(deck_bytes(titles)));
    let reads = Rc::new(Cell::new(0));
    let mut s = Session::with_new();
    s.execute("slide.new", &json!({"layout": "blank"})).unwrap();
    s.execute("slide.go", &json!({"index": 0})).unwrap();
    let (f, r) = (Rc::clone(&file), Rc::clone(&reads));
    let services = Services {
        pick_open: Some(Box::new(|_| Some("/tmp/src.deckcraft".to_string()))),
        read: Some(Box::new(move |_| {
            r.set(r.get() + 1);
            Ok(f.borrow().clone())
        })),
        ..Services::default()
    };
    let mut h = Harness::builder()
        .with_context_setup(crate::framework::install_headless)
        .with_size(egui::vec2(1400.0, 900.0))
        .with_step_dt(1.0 / 60.0)
        .build_ui_state(
            |ui, app: &mut SlideApp| {
                app.logic(ui.ctx());
                app.ui(ui);
            },
            SlideApp::new(s, services),
        );
    h.run_steps(3);
    Rig { h, file, reads }
}

fn titles(h: &Harness<'_, SlideApp>) -> Vec<String> {
    h.state().session.active().unwrap().doc.slides.iter().map(|s| s.title()).collect()
}

fn current(h: &Harness<'_, SlideApp>) -> usize {
    h.state().session.active().unwrap().selection.slide
}

fn open(h: &mut Harness<'_, SlideApp>, p: serde_json::Value) {
    h.state_mut().run("app.reuseSlidesDialog", p).unwrap();
    h.run_steps(3);
}

fn browse(h: &mut Harness<'_, SlideApp>) {
    h.get_by_label("Browse…").click();
    h.run_steps(3);
}

fn click(h: &mut Harness<'_, SlideApp>, label: &str) {
    h.get_by_label(label).click();
    h.run_steps(3);
}

fn pane_open(h: &Harness<'_, SlideApp>) -> bool {
    h.state().ui.pane.as_deref() == Some("reuse")
}

#[test]
fn the_command_opens_the_pane_without_picking() {
    let mut r = rig(&["A", "B", "C"]);
    open(&mut r.h, json!({}));
    assert!(pane_open(&r.h));
    assert!(r.h.state().dialog.is_none());
    assert_eq!(titles(&r.h).len(), 2, "nothing inserted yet");
    assert_eq!(r.reads.get(), 0, "no file read before Browse");
    r.h.get_by_label("Choose a presentation to reuse slides from");
}

#[test]
fn clicking_rows_inserts_each_after_the_current_slide_and_the_pane_stays() {
    let mut r = rig(&["A", "B", "C"]);
    open(&mut r.h, json!({}));
    browse(&mut r.h);
    for row in ["1  A", "2  B", "3  C"] {
        r.h.get_by_label(row);
    }
    click(&mut r.h, "2  B");
    let t = titles(&r.h);
    assert_eq!(t.len(), 3);
    assert_eq!(t[1], "B");
    assert_eq!(current(&r.h), 1);
    assert!(pane_open(&r.h));
    click(&mut r.h, "3  C");
    let t = titles(&r.h);
    assert_eq!(t.len(), 4);
    assert_eq!(t[2], "C", "after the slide that became current: {t:?}");
    assert_eq!(current(&r.h), 2);
    assert!(pane_open(&r.h));
}

#[test]
fn insert_all_slides_is_one_undo_step() {
    let mut r = rig(&["A", "B", "C"]);
    open(&mut r.h, json!({}));
    browse(&mut r.h);
    let before = titles(&r.h);
    r.h.get_by_label("2  B").click_secondary();
    r.h.run_steps(3);
    click(&mut r.h, "Insert All Slides");
    let t = titles(&r.h);
    assert_eq!(t.len(), before.len() + 3);
    assert_eq!(&t[1..4], &["A".to_string(), "B".to_string(), "C".to_string()], "{t:?}");
    assert!(pane_open(&r.h));
    r.h.state_mut().run("edit.undo", json!({})).unwrap();
    r.h.run_steps(2);
    assert_eq!(titles(&r.h), before);
}

#[test]
fn keep_formatting_sets_the_flag_and_brings_the_source_master() {
    let mut r = rig(&["A"]);
    open(&mut r.h, json!({"keepFormatting": true}));
    assert!(r.h.state().reuse_keep);
    browse(&mut r.h);
    let masters = r.h.state().session.active().unwrap().doc.masters.len();
    click(&mut r.h, "1  A");
    assert!(r.h.state().session.active().unwrap().doc.masters.len() > masters, "the source master came with the slide");
    // Without it, the slide takes this presentation's formatting.
    open(&mut r.h, json!({}));
    assert!(!r.h.state().reuse_keep);
    let masters = r.h.state().session.active().unwrap().doc.masters.len();
    click(&mut r.h, "1  A");
    assert_eq!(r.h.state().session.active().unwrap().doc.masters.len(), masters);
}

#[test]
fn closing_the_pane_drops_the_list_and_thumbnails() {
    let mut r = rig(&["A", "B"]);
    open(&mut r.h, json!({}));
    browse(&mut r.h);
    assert!(r.h.state().reuse_list.is_some() && r.h.state().reuse_preview.is_some());
    r.h.state_mut().ui.pane = None;
    r.h.run_steps(1);
    assert!(r.h.state().reuse_list.is_none());
    assert!(r.h.state().reuse_preview.is_none());
}

#[test]
fn inserts_the_bytes_read_at_browse() {
    let mut r = rig(&["A", "B"]);
    open(&mut r.h, json!({}));
    browse(&mut r.h);
    *r.file.borrow_mut() = deck_bytes(&["Other", "Else"]);
    click(&mut r.h, "1  A");
    let t = titles(&r.h);
    assert!(t.contains(&"A".to_string()) && !t.contains(&"Other".to_string()), "{t:?}");
}
