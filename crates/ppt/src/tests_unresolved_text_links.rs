//! Text ranges with a hyperlink action (InteractiveInfoAtom action 4, [MS-PPT] 2.9.56) whose
//! ExHyperlink can't be resolved still mark the run as a link (NoAction), so it draws in the scheme's
//! hyperlink colour, underlined, as PowerPoint does. Shape actions are unaffected.
#![allow(clippy::unwrap_used)]

use deckcraft_model::text::Action;

use super::super::{anchor, fsp, text_box};
use super::{ex_obj_list, file_with, info};
use crate::doc::rt;
use crate::record::build::{atom, container};

const TEXT: &str = "Visit site now";

fn range(begin: i32, end: i32) -> Vec<u8> {
    let mut b = begin.to_le_bytes().to_vec();
    b.extend_from_slice(&end.to_le_bytes());
    atom(0x0FDF, 0, &b)
}

/// The click action of each run of `TEXT` after importing it with one link over "site".
fn click_spans(link_info: Vec<u8>) -> Vec<(String, Option<Action>)> {
    let kids = vec![fsp(1, 2049, 0xA00), anchor(100, 100, 200, 600), text_box(4, TEXT, &[link_info, range(6, 10)])];
    let shape = container(rt::SP_CONTAINER, 0, &kids);
    let p = crate::import(&file_with(&[ex_obj_list()], &[shape])).unwrap();
    let tb = p.slides[0].shapes[0].text.as_ref().unwrap();
    let mut out: Vec<(String, Option<Action>)> = vec![];
    for r in tb.paragraphs.iter().flat_map(|para| &para.runs) {
        if r.text.is_empty() {
            continue;
        }
        let click = r.props.link.as_ref().map(|h| h.action.clone());
        match out.last_mut() {
            Some(last) if last.1 == click => last.0.push_str(&r.text),
            _ => out.push((r.text.clone(), click)),
        }
    }
    out
}

fn linked_no_action() -> Vec<(String, Option<Action>)> {
    vec![("Visit ".into(), None), ("site".into(), Some(Action::NoAction)), (" now".into(), None)]
}

#[test]
fn slide_link_to_a_missing_slide_still_links_the_range() {
    // ExHyperlink 5 = location "999,2,Nowhere": no such slide.
    assert_eq!(click_spans(info(0, 4, 0, 0, 7, 5, None)), linked_no_action());
}

#[test]
fn link_with_no_target_or_location_still_links_the_range() {
    // ExHyperlink 6 has empty target and location; type 7 (slide) can't resolve.
    assert_eq!(click_spans(info(0, 4, 0, 0, 7, 6, None)), linked_no_action());
}

#[test]
fn link_to_a_missing_exhyperlink_still_links_the_range() {
    assert_eq!(click_spans(info(0, 4, 0, 0, 8, 77, None)), linked_no_action());
}

/// Guard: a resolvable URL link keeps its URL.
#[test]
fn resolvable_links_are_unchanged() {
    let got = click_spans(info(0, 4, 0, 0, 8, 1, None));
    assert_eq!(got[1], ("site".into(), Some(Action::Url { url: "http://example.com/".into() })));
}

/// Guard: an action that isn't a hyperlink and doesn't resolve leaves the text unlinked.
#[test]
fn non_hyperlink_unresolved_actions_stay_unlinked() {
    assert_eq!(click_spans(info(0, 42, 0, 0, 0xFF, 0, None)), vec![(TEXT.to_string(), None)]);
}
