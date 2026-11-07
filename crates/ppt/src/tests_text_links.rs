//! Hyperlinks and actions on text ranges: an `InteractiveInfo` container followed by a
//! `TextInteractiveInfoAtom` (0x0FDF, [MS-PPT] 2.9.56-2.9.59) inside the shape's client text box.
#![allow(clippy::unwrap_used)]

use deckcraft_model::text::Action;

use super::super::{anchor, fsp, text_box};
use super::{ex_obj_list, file_with, info};
use crate::doc::rt;
use crate::record::build::{atom, container};

const TEXT: &str = "Visit site now";

/// A `TextInteractiveInfoAtom` (instance 0 click, 1 hover) over `[begin, end)`.
fn range(instance: u16, begin: i32, end: i32) -> Vec<u8> {
    let mut b = begin.to_le_bytes().to_vec();
    b.extend_from_slice(&end.to_le_bytes());
    atom(0x0FDF, instance, &b)
}

/// One text shape holding `TEXT` with `extra` records after the text atoms, plus optional
/// shape-level client data.
fn import(extra: &[Vec<u8>], client_data: Option<Vec<u8>>) -> deckcraft_model::Presentation {
    let mut kids = vec![fsp(1, 2049, 0xA00), anchor(100, 100, 200, 600)];
    kids.extend(client_data);
    kids.push(text_box(4, TEXT, extra));
    let shape = container(rt::SP_CONTAINER, 0, &kids);
    crate::import(&file_with(&[ex_obj_list()], &[shape])).unwrap()
}

/// The text cut into spans of equal (click, hover) actions, adjacent equal spans joined.
fn spans(p: &deckcraft_model::Presentation) -> Vec<(String, Option<Action>, Option<Action>)> {
    let tb = p.slides[0].shapes[0].text.as_ref().unwrap();
    let mut out: Vec<(String, Option<Action>, Option<Action>)> = vec![];
    for r in tb.paragraphs.iter().flat_map(|para| &para.runs) {
        if r.text.is_empty() {
            continue;
        }
        let click = r.props.link.as_ref().map(|h| h.action.clone());
        let hover = r.props.hover.as_ref().map(|h| h.action.clone());
        match out.last_mut() {
            Some(last) if last.1 == click && last.2 == hover => last.0.push_str(&r.text),
            _ => out.push((r.text.clone(), click, hover)),
        }
    }
    out
}

fn url(u: &str) -> Option<Action> {
    Some(Action::Url { url: u.into() })
}

/// Guard: text without link records has no run links.
#[test]
fn text_without_links_has_none() {
    assert_eq!(spans(&import(&[], None)), vec![(TEXT.to_string(), None, None)]);
}

#[test]
fn a_click_link_covers_its_range_only() {
    // Hyperlink id 1 = http://example.com/, hyperlink type 8 (URL).
    let p = import(&[info(0, 4, 0, 0, 8, 1, None), range(0, 6, 10)], None);
    assert_eq!(
        spans(&p),
        vec![("Visit ".into(), None, None), ("site".into(), url("http://example.com/"), None), (" now".into(), None, None)]
    );
}

#[test]
fn hover_and_two_click_links_each_anchor_their_own_container() {
    let p = import(
        &[
            info(0, 4, 0, 0, 8, 1, None),
            range(0, 0, 5),
            info(0, 3, 1, 0, 0, 0, None), // jump: next slide
            range(0, 11, 14),
            info(1, 3, 6, 0, 0, 0, None), // hover: end show
            range(1, 6, 10),
        ],
        None,
    );
    assert_eq!(
        spans(&p),
        vec![
            ("Visit".into(), url("http://example.com/"), None),
            (" ".into(), None, None),
            ("site".into(), None, Some(Action::EndShow)),
            (" ".into(), None, None),
            ("now".into(), Some(Action::NextSlide), None),
        ]
    );
}

#[test]
fn bad_ranges_are_ignored_or_clamped() {
    let link = || info(0, 4, 0, 0, 8, 1, None);
    // begin >= end, negative begin, begin past the text, short atom, no preceding container: ignored.
    for extra in [
        vec![link(), range(0, 5, 5)],
        vec![link(), range(0, -3, 4)],
        vec![link(), range(0, 40, 50)],
        vec![link(), atom(0x0FDF, 0, &[6, 0, 0, 0])],
        vec![range(0, 6, 10)],
        vec![link(), range(1, 6, 10)],
    ] {
        assert_eq!(spans(&import(&extra, None)), vec![(TEXT.to_string(), None, None)], "{extra:?}");
    }
    // end past the text: clamped.
    let p = import(&[link(), range(0, 6, 99)], None);
    assert_eq!(spans(&p), vec![("Visit ".into(), None, None), ("site now".into(), url("http://example.com/"), None)]);
}

/// A shape-level action stays on the shape, not on its text.
#[test]
fn shape_actions_stay_on_the_shape() {
    let p = import(&[], Some(container(rt::CLIENT_DATA, 0, &[info(0, 3, 1, 0, 0, 0, None)])));
    assert_eq!(p.slides[0].shapes[0].click.as_ref().map(|h| h.action.clone()), Some(Action::NextSlide));
    assert_eq!(spans(&p), vec![(TEXT.to_string(), None, None)]);
}
