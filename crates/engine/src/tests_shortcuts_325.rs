//! PowerPoint's published Windows and Mac shortcuts (from storytold/deckcraft#325), driven through
//! `Session::key` as the keyboard, the control channel and MCP send them. Each binding is checked
//! on its own platform, and where the other platform's PowerPoint differs, that the key there does
//! nothing or keeps its old meaning.

use serde_json::{Value, json};

use crate::Session;
use crate::cmd::base64_encode;
use crate::tools::Mods;
use deckcraft_model::ShapeId;

const NONE: Mods = Mods { shift: false, alt: false, cmd: false };
const CMD: Mods = Mods { shift: false, alt: false, cmd: true };
const CMD_SHIFT: Mods = Mods { shift: true, alt: false, cmd: true };
const CMD_ALT: Mods = Mods { shift: false, alt: true, cmd: true };
const CMD_ALT_SHIFT: Mods = Mods { shift: true, alt: true, cmd: true };
const ALT: Mods = Mods { shift: false, alt: true, cmd: false };
const SHIFT: Mods = Mods { shift: true, alt: false, cmd: false };

fn session(mac: bool) -> Session {
    let mut s = Session::with_new();
    s.mac_keys = mac;
    s
}

fn key(s: &mut Session, k: &str, m: Mods) -> Value {
    s.key(k, m).unwrap()
}

fn n_slides(s: &Session) -> usize {
    s.doc().unwrap().doc.slides.len()
}

fn rect(s: &mut Session, x: f64) -> u32 {
    s.execute("shape.insert", &json!({"preset": "rect", "rect": [x, 100, 100, 50]})).unwrap()["id"].as_u64().unwrap() as u32
}

fn select(s: &mut Session, ids: &[u32]) {
    s.execute("edit.select", &json!({"ids": ids})).unwrap();
}

fn xfrm(s: &Session, id: u32) -> deckcraft_geom::Xfrm {
    s.doc().unwrap().shape(ShapeId(id)).unwrap().xfrm.unwrap()
}

/// Shape ids on the current slide, back to front.
fn order(s: &Session) -> Vec<u32> {
    s.doc().unwrap().current_slide().unwrap().shapes.iter().map(|x| x.id.0).collect()
}

fn groups(s: &Session) -> usize {
    s.doc().unwrap().current_slide().unwrap().shapes.iter().filter(|x| x.is_group()).count()
}

fn slide_ids(s: &Session) -> Vec<u32> {
    s.doc().unwrap().doc.slides.iter().map(|x| x.id.0).collect()
}

/// A session on a blank slide with three rectangles, back to front.
fn three_shapes(mac: bool) -> (Session, [u32; 3]) {
    let mut s = session(mac);
    s.execute("slide.new", &json!({"layout": "blank"})).unwrap();
    let ids = [rect(&mut s, 10.0), rect(&mut s, 200.0), rect(&mut s, 400.0)];
    (s, ids)
}

#[test]
fn ctrl_m_adds_a_slide_on_windows_only() {
    let mut win = session(false);
    key(&mut win, "m", CMD);
    assert_eq!(n_slides(&win), 2, "Ctrl+M: New Slide");
    let mut mac = session(true);
    assert_eq!(key(&mut mac, "m", CMD)["handled"], false, "Cmd+M is the system's Minimize on a Mac");
    assert_eq!(n_slides(&mac), 1);
    key(&mut mac, "n", CMD_SHIFT);
    assert_eq!(n_slides(&mac), 2, "Cmd+Shift+N still adds a slide");
}

#[test]
fn ctrl_shift_d_duplicates_the_slide_on_both() {
    for mac in [false, true] {
        let mut s = session(mac);
        let before = n_slides(&s);
        assert_eq!(key(&mut s, "d", CMD_SHIFT)["command"], "slide.duplicate", "mac {mac}");
        assert!(n_slides(&s) > before, "mac {mac}");
    }
}

#[test]
fn ctrl_up_down_move_the_slide() {
    for mac in [false, true] {
        let mut s = session(mac);
        for t in ["b", "c", "d"] {
            s.execute("slide.new", &json!({"title": t})).unwrap();
        }
        let moved = slide_ids(&s)[3];
        key(&mut s, "Up", CMD);
        assert_eq!(slide_ids(&s).iter().position(|x| *x == moved), Some(2), "one place up (mac {mac})");
        key(&mut s, "Up", CMD_SHIFT);
        assert_eq!(slide_ids(&s).first(), Some(&moved), "to the start (mac {mac})");
        key(&mut s, "Down", CMD);
        assert_eq!(slide_ids(&s).iter().position(|x| *x == moved), Some(1), "one place down (mac {mac})");
        key(&mut s, "Down", CMD_SHIFT);
        assert_eq!(slide_ids(&s).last(), Some(&moved), "to the end (mac {mac})");
        let before = slide_ids(&s);
        key(&mut s, "Down", CMD);
        assert_eq!(slide_ids(&s), before, "already last");
    }
}

#[test]
fn ctrl_up_moves_every_selected_slide() {
    let mut s = session(false);
    for t in ["b", "c", "d"] {
        s.execute("slide.new", &json!({"title": t})).unwrap();
    }
    let ids = slide_ids(&s);
    s.execute("slide.go", &json!({"index": 2})).unwrap();
    s.execute("slide.selectRange", &json!({"to": 3})).unwrap();
    key(&mut s, "Up", CMD_SHIFT);
    assert_eq!(slide_ids(&s), vec![ids[2], ids[3], ids[0], ids[1]], "both selected slides go to the start, in order");
}

#[test]
fn group_ungroup_regroup_on_windows() {
    let (mut s, [a, b, _]) = three_shapes(false);
    select(&mut s, &[a, b]);
    assert_eq!(key(&mut s, "g", CMD)["command"], "arrange.group");
    assert_eq!(groups(&s), 1, "Ctrl+G groups");
    assert_eq!(key(&mut s, "g", CMD_SHIFT)["command"], "arrange.ungroup");
    assert_eq!(groups(&s), 0, "Ctrl+Shift+G ungroups");
    assert_eq!(key(&mut s, "j", CMD_SHIFT)["command"], "arrange.regroup");
    assert_eq!(groups(&s), 1, "Ctrl+Shift+J regroups");
}

#[test]
fn mac_keeps_its_group_keys() {
    let (mut s, [a, b, _]) = three_shapes(true);
    select(&mut s, &[a, b]);
    assert_eq!(key(&mut s, "g", CMD)["handled"], false, "Cmd+G isn't Group on a Mac");
    assert_eq!(groups(&s), 0);
    key(&mut s, "g", CMD_ALT);
    assert_eq!(groups(&s), 1, "Cmd+Option+G groups");
}

#[test]
fn mac_order_keys() {
    let (mut s, [a, b, c]) = three_shapes(true);
    select(&mut s, &[a]);
    key(&mut s, "f", CMD_ALT_SHIFT);
    assert_eq!(order(&s), vec![b, a, c], "Cmd+Option+Shift+F: Bring Forward");
    key(&mut s, "f", CMD_SHIFT);
    assert_eq!(order(&s), vec![b, c, a], "Cmd+Shift+F: Bring to Front");
    key(&mut s, "b", CMD_ALT_SHIFT);
    assert_eq!(order(&s), vec![b, a, c], "Cmd+Option+Shift+B: Send Backward");
    key(&mut s, "b", CMD_SHIFT);
    assert_eq!(order(&s), vec![a, b, c], "Cmd+Shift+B: Send to Back");

    // On Windows Ctrl+Shift+F and Ctrl+Shift+B aren't order keys.
    let (mut w, [a, b, c]) = three_shapes(false);
    select(&mut w, &[a]);
    let _ = w.key("f", CMD_SHIFT);
    let _ = w.key("b", CMD_ALT_SHIFT);
    assert_eq!(order(&w), vec![a, b, c]);
}

#[test]
fn mac_animation_painter_keys() {
    let (mut s, [a, b, _]) = three_shapes(true);
    s.execute("animation.add", &json!({"effect": "fade", "ids": [a]})).unwrap();
    select(&mut s, &[a]);
    assert_eq!(key(&mut s, "c", CMD_ALT_SHIFT)["command"], "animation.painter");
    select(&mut s, &[b]);
    assert_eq!(key(&mut s, "v", CMD_ALT_SHIFT)["command"], "animation.painterApply");
    let animated = |s: &Session, id: u32| s.doc().unwrap().current_slide().unwrap().animations.iter().any(|x| x.shape == ShapeId(id));
    assert!(animated(&s, b), "the copied animation reaches the other shape");
}

#[test]
fn alt_left_right_rotate_15_degrees() {
    for mac in [false, true] {
        let (mut s, [a, ..]) = three_shapes(mac);
        select(&mut s, &[a]);
        let before = xfrm(&s, a);
        key(&mut s, "Right", ALT);
        assert_eq!(xfrm(&s, a).rot, 15.0, "mac {mac}");
        key(&mut s, "Left", ALT);
        key(&mut s, "Left", ALT);
        assert_eq!(xfrm(&s, a).rot, 345.0, "mac {mac}");
        assert_eq!((xfrm(&s, a).x, xfrm(&s, a).y), (before.x, before.y), "rotating doesn't move it");
    }
}

#[test]
fn ctrl_arrows_nudge_one_point() {
    for mac in [false, true] {
        let (mut s, [a, ..]) = three_shapes(mac);
        select(&mut s, &[a]);
        let x0 = xfrm(&s, a);
        key(&mut s, "Right", CMD);
        assert_eq!(xfrm(&s, a).x, x0.x + 1.0, "mac {mac}");
        key(&mut s, "Down", CMD);
        assert_eq!(xfrm(&s, a).y, x0.y + 1.0, "mac {mac}");
        key(&mut s, "Right", NONE);
        assert!(xfrm(&s, a).x > x0.x + 1.0, "a plain arrow still moves further");
    }
}

#[test]
fn shift_arrows_resize() {
    for mac in [false, true] {
        let (mut s, [a, ..]) = three_shapes(mac);
        select(&mut s, &[a]);
        let x0 = xfrm(&s, a);
        key(&mut s, "Right", SHIFT);
        assert!(xfrm(&s, a).w > x0.w, "Shift+Right widens (mac {mac})");
        key(&mut s, "Up", SHIFT);
        assert!(xfrm(&s, a).h > x0.h, "Shift+Up heightens (mac {mac})");
        key(&mut s, "Left", SHIFT);
        key(&mut s, "Left", SHIFT);
        assert!(xfrm(&s, a).w < x0.w, "Shift+Left narrows (mac {mac})");
        assert_eq!((xfrm(&s, a).x, xfrm(&s, a).y), (x0.x, x0.y), "resizing keeps the corner");
    }
}

#[test]
fn arrows_while_editing_text_keep_moving_the_caret() {
    let (mut s, [a, ..]) = three_shapes(false);
    s.execute("text.set", &json!({"id": a, "text": "one two"})).unwrap();
    s.execute("text.edit", &json!({"id": a, "at": [0, 0]})).unwrap();
    let x0 = xfrm(&s, a);
    key(&mut s, "Right", CMD);
    key(&mut s, "Right", SHIFT);
    assert_eq!(xfrm(&s, a), x0, "editing text, Ctrl+Right and Shift+Right are text keys");
}

#[test]
fn ctrl_alt_5_selects_the_first_object_on_windows() {
    let (mut s, [a, _, c]) = three_shapes(false);
    select(&mut s, &[c]);
    key(&mut s, "5", CMD_ALT);
    assert_eq!(s.doc().unwrap().selection.shapes, vec![ShapeId(a)]);
    // Not while editing text: Ctrl+Alt+5 there leaves the editing alone.
    s.execute("text.edit", &json!({"id": c})).unwrap();
    key(&mut s, "5", CMD_ALT);
    assert!(s.doc().unwrap().selection.text.is_some());
    let (mut m, [_, _, c]) = three_shapes(true);
    select(&mut m, &[c]);
    key(&mut m, "5", CMD_ALT);
    assert_eq!(m.doc().unwrap().selection.shapes, vec![ShapeId(c)], "not a Mac key");
}

fn wav() -> Vec<u8> {
    let rate = 8000u32;
    let data: Vec<u8> = (0..rate / 4).flat_map(|i| (((i as f32 * 0.3).sin() * 3000.0) as i16).to_le_bytes()).collect();
    let mut b = b"RIFF".to_vec();
    b.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&rate.to_le_bytes());
    b.extend_from_slice(&(rate * 2).to_le_bytes());
    b.extend_from_slice(&2u16.to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&(data.len() as u32).to_le_bytes());
    b.extend_from_slice(&data);
    b
}

fn audio(mac: bool) -> (Session, u32) {
    let mut s = session(mac);
    s.execute("slide.new", &json!({"layout": "blank"})).unwrap();
    let id = s.execute("insert.audio", &json!({"name": "tone.wav", "data": base64_encode(&wav())})).unwrap()["id"].as_u64().unwrap() as u32;
    select(&mut s, &[id]);
    s.ui_requests.clear();
    (s, id)
}

fn toggles(s: &Session) -> usize {
    s.ui_requests.iter().filter(|r| matches!(r, crate::UiRequest::Media { action, .. } if action == "toggle")).count()
}

#[test]
fn space_plays_media_by_platform() {
    let (mut mac, _) = audio(true);
    assert_eq!(key(&mut mac, "Space", NONE)["command"], "media.toggle", "Space on a Mac");
    assert_eq!(mac.type_text(" ").unwrap()["handled"], false, "the space doesn't become the clip's text");
    assert_eq!(mac.doc().unwrap().selection.text, None);

    let (mut win, _) = audio(false);
    assert_eq!(key(&mut win, "Space", CMD)["command"], "media.toggle", "Ctrl+Space on Windows");
    assert_eq!(toggles(&win), 1);
    let _ = win.key("Space", NONE);
    assert_eq!(toggles(&win), 1, "plain Space doesn't play on Windows");
}

#[test]
fn clear_formatting_and_redo_share_cmd_shift_z() {
    for mac in [false, true] {
        let mut s = session(mac);
        let title = s.doc().unwrap().current_slide().unwrap().shapes[0].id.0;
        s.execute("text.set", &json!({"id": title, "text": "Hello"})).unwrap();
        select(&mut s, &[title]);
        s.execute("format.bold", &json!({"on": true})).unwrap();
        let bold = |s: &mut Session| s.execute("format.state", &json!({})).unwrap()["bold"] == true;
        assert!(bold(&mut s));
        if mac {
            key(&mut s, "z", CMD);
            assert!(!bold(&mut s), "undone");
            assert_eq!(key(&mut s, "z", CMD_SHIFT)["command"], "edit.redo", "Cmd+Shift+Z is Redo on a Mac");
            assert!(bold(&mut s), "redone, not cleared");
        } else {
            assert_eq!(key(&mut s, "z", CMD_SHIFT)["command"], "format.clear", "Ctrl+Shift+Z clears character formatting on Windows");
            assert!(!bold(&mut s));
        }
    }
}
