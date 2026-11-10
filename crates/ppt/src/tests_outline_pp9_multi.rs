//! An `OutlineTextProps9Container` (0x0FAE) holds an array of `OutlineTextProps9Entry` records: each an
//! `OutlineTextPropsHeaderExAtom` (0x0FAF) followed by its `StyleTextProp9Atom` (0x0FAC). PowerPoint
//! writes every slide's entries into one container, so entries after the first must be read too.
#![allow(clippy::unwrap_used)]

use super::{BODY, auto, body_bullets, import, prop9};
use crate::record::build::{atom, container};
use super::super::SLIDE_ID;

/// One `OutlineTextProps9Entry`: header for block `index` of `slide_id` (text type `tx_type`) + its props.
fn pair(index: u16, slide_id: u32, tx_type: u32, entries: &[Vec<u8>]) -> Vec<Vec<u8>> {
    let mut head = slide_id.to_le_bytes().to_vec();
    head.extend_from_slice(&tx_type.to_le_bytes());
    vec![atom(0x0FAF, index, &head), atom(0x0FAC, 0, &entries.concat())]
}

fn one_container(pairs: &[Vec<Vec<u8>>]) -> Vec<u8> {
    container(0x0FAE, 0, &pairs.concat())
}

#[test]
fn body_entry_after_another_slides_entry_is_read() {
    assert!(BODY.contains('\r'));
    let c = one_container(&[pair(1, SLIDE_ID + 7, 1, &[prop9(1, 7, 1)]), pair(1, SLIDE_ID, 1, &[prop9(1, 3, 3)])]);
    let p = import(&[c], &[]);
    assert_eq!(body_bullets(&p), vec![auto("arabicPeriod", 3), auto("arabicPeriod", 3)]);
}

#[test]
fn body_entry_after_the_title_entry_is_read() {
    let c = one_container(&[pair(0, SLIDE_ID, 0, &[prop9(1, 7, 1)]), pair(1, SLIDE_ID, 1, &[prop9(1, 3, 3)])]);
    let p = import(&[c], &[]);
    assert_eq!(body_bullets(&p), vec![auto("arabicPeriod", 3), auto("arabicPeriod", 3)]);
}

#[test]
fn third_entry_of_four_is_read() {
    let c = one_container(&[
        pair(1, SLIDE_ID + 1, 1, &[prop9(1, 7, 1)]),
        pair(1, SLIDE_ID + 2, 1, &[prop9(1, 7, 1)]),
        pair(1, SLIDE_ID, 1, &[prop9(1, 3, 2)]),
        pair(1, SLIDE_ID + 3, 1, &[prop9(1, 7, 1)]),
    ]);
    let p = import(&[c], &[]);
    assert_eq!(body_bullets(&p), vec![auto("arabicPeriod", 2), auto("arabicPeriod", 2)]);
}

#[test]
fn first_pair_still_wins_for_a_repeated_key() {
    let c = one_container(&[pair(1, SLIDE_ID, 1, &[prop9(1, 3, 3)]), pair(1, SLIDE_ID, 1, &[prop9(1, 7, 1)])]);
    let p = import(&[c], &[]);
    assert_eq!(body_bullets(&p), vec![auto("arabicPeriod", 3), auto("arabicPeriod", 3)]);
}
