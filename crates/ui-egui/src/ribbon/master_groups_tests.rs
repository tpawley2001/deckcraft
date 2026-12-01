//! New Slide / Layout galleries and the slide Layout menus list every slide master's layouts, grouped by master (#2483).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use deckcraft_engine::Session;
use deckcraft_model::{LayoutId, MasterId, Presentation, defaults};
use egui::accesskit::Role;
use egui::{Event, Modifiers, PointerButton};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;

use super::galleries::layout_groups;
use crate::{Services, SlideApp};

/// Adds a copy of the first master with fresh ids, theme `theme`, name `name` and layouts renamed "B: <name>".
fn add_second_master(doc: &mut Presentation, theme: &str, name: &str) {
    let mut second = (*doc.masters[0]).clone();
    second.id = MasterId(doc.alloc_id().unwrap());
    second.theme.name = theme.into();
    second.name = name.into();
    for layout in &mut second.layouts {
        layout.id = LayoutId(doc.alloc_id().unwrap());
        layout.name = format!("B: {}", layout.name);
    }
    doc.masters.push(Arc::new(second));
}

fn two_master_session() -> Session {
    let mut s = Session::with_new();
    s.edit(|doc, _| {
        add_second_master(doc, "Second Theme", "");
        Ok(())
    })
    .unwrap();
    s
}

fn harness(session: Session) -> Harness<'static, SlideApp> {
    let mut h = crate::test_harness::harness_with(session, Services::default(), Harness::builder().with_size(egui::vec2(1800.0, 1000.0)), |_| {});
    h.state_mut().ui.tab = "Home".into();
    h.run_steps(3);
    h
}

fn click_at(h: &mut Harness<'static, SlideApp>, pos: egui::Pos2) {
    h.input_mut().events.push(Event::PointerMoved(pos));
    h.run_steps(2);
    for pressed in [true, false] {
        h.input_mut().events.push(Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
        h.run_steps(2);
    }
    h.run_steps(2);
}

fn layout_named(s: &Session, name: &str) -> LayoutId {
    s.doc().unwrap().doc.masters.iter().flat_map(|m| m.layouts.iter()).find(|l| l.name == name).unwrap().id
}

fn master_of(s: &Session, id: LayoutId) -> usize {
    s.doc().unwrap().doc.masters.iter().position(|m| m.layout(id).is_some()).unwrap()
}

#[test]
fn groups_follow_master_order_with_theme_headings() {
    let s = two_master_session();
    let doc = &s.doc().unwrap().doc;
    let groups = layout_groups(doc);
    assert_eq!(groups.iter().map(|g| g.master).collect::<Vec<_>>(), [0, 1]);
    assert_eq!(groups[0].heading, doc.masters[0].theme.name);
    assert_eq!(groups[1].heading, "Second Theme");
    assert!(groups[1].layouts.iter().all(|(_, name, _)| name.starts_with("B: ")));
    assert!(!groups[0].layouts.iter().any(|(_, name, _)| name.starts_with("B: ")));
}

#[test]
fn a_single_master_is_one_group_in_layout_order() {
    let doc = defaults::new_presentation(None);
    let groups = layout_groups(&doc);
    assert_eq!(groups.len(), 1);
    let expected: Vec<_> = doc.masters[0].layouts.iter().enumerate().map(|(i, l)| (i, l.name.clone(), l.id)).collect();
    assert_eq!(groups[0].layouts, expected);
}

#[test]
fn an_unnamed_master_is_headed_by_its_number() {
    let mut doc = defaults::new_presentation(None);
    add_second_master(&mut doc, "", "");
    assert_eq!(layout_groups(&doc)[1].heading, "Slide Master 2");
}

#[test]
fn new_slide_gallery_offers_the_second_masters_layouts() {
    let mut h = harness(two_master_session());
    let before = h.state().session.doc().unwrap().doc.slides.len();
    let arrow = h.get_by_role_and_label(Role::Button, "New Slide options").rect().center();
    click_at(&mut h, arrow);
    assert!(h.query_by_label("Second Theme").is_some(), "the second master's heading is shown");
    let tile = h.query_all_by_label("B: Two Content").next().expect("a tile for the second master's layout").rect().center();
    click_at(&mut h, tile);
    let s = &h.state().session;
    assert_eq!(s.doc().unwrap().doc.slides.len(), before + 1);
    let st = s.doc().unwrap();
    let layout = st.doc.slides[st.selection.slide].layout;
    assert_eq!(layout, layout_named(s, "B: Two Content"));
    assert_eq!(master_of(s, layout), 1);
}

#[test]
fn thumbnail_layout_menu_applies_the_second_masters_layout() {
    let mut h = harness(two_master_session());
    let ctx = h.ctx.clone();
    let (request, _) = craft::automation::control::ControlRequest::new("ui.contextMenu", json!({"part": "thumbs", "key": 0}));
    let _ = crate::control::handle(h.state_mut(), &ctx, &request);
    h.run_steps(4);
    let row = h.query_all_by_role_and_label(Role::MenuItem, "Layout").next().expect("Layout row").rect().center();
    click_at(&mut h, row);
    let item = h.query_all_by_label("B: Blank").next().expect("the second master's layout in the menu").rect().center();
    click_at(&mut h, item);
    let s = &h.state().session;
    assert_eq!(s.doc().unwrap().doc.slides[0].layout, layout_named(s, "B: Blank"));
}
