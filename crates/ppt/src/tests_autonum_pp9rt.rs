//! Which `StyleTextProp9` entry numbers a paragraph: the one `CFStyle.pp9rt` of its text run
//! names ([MS-PPT] 2.9.13, bits 10-13 of `TextCFException.fontStyle`, mask bits 10-13), not the
//! index of its PF run. PF runs can hold several paragraphs, so the two indices drift apart: a
//! real deck with 10 PF runs and pp9rt 0..6 shows "1. 2. 3. 4." in PowerPoint.
#![allow(clippy::unwrap_used)]

use deckcraft_model::text::Bullet;

use super::super::{anchor, fsp, text_box};
use super::{ex_obj_list, file_with};
use crate::doc::rt;
use crate::record::build::{atom, container};
use crate::text::tests::pf_bytes;

/// "Head" (no bullet), "One", its continuation line "\tmore" (bullets off), "Two", "Three".
const TEXT: &str = "Head\rOne\r\tmore\rTwo\rThree";

/// A CF exception carrying only `pp9rt` (mask bits 10-13, fontStyle bits 10-13) and a size.
fn cf_pp9rt(pp9rt: u16) -> Vec<u8> {
    let mut v = (0x0002_3C00u32).to_le_bytes().to_vec(); // pp9rt + size
    v.extend_from_slice(&(pp9rt << 10).to_le_bytes());
    v.extend_from_slice(&24u16.to_le_bytes());
    v
}

/// `StyleTextPropAtom`: PF runs (len, bullet on/off), then CF runs (len, pp9rt).
fn style(pf: &[(u32, bool)], cf: &[(u32, u16)]) -> Vec<u8> {
    let mut s = vec![];
    for &(n, on) in pf {
        s.extend_from_slice(&n.to_le_bytes());
        s.extend_from_slice(&0u16.to_le_bytes());
        s.extend_from_slice(&pf_bytes(0, on));
    }
    for &(n, rt9) in cf {
        s.extend_from_slice(&n.to_le_bytes());
        s.extend_from_slice(&cf_pp9rt(rt9));
    }
    s
}

/// `TextPFException9` with fBulletHasAutoNumber and an optional scheme, then empty CF9 / SI.
fn prop9(has_auto: u16, scheme: Option<(u16, i16)>) -> Vec<u8> {
    let mut masks = 1u32 << 25;
    let mut tail = has_auto.to_le_bytes().to_vec();
    if let Some((s, start)) = scheme {
        masks |= 1 << 24;
        tail.extend_from_slice(&s.to_le_bytes());
        tail.extend_from_slice(&start.to_le_bytes());
    }
    let mut v = masks.to_le_bytes().to_vec();
    v.extend_from_slice(&tail);
    v.extend_from_slice(&0u32.to_le_bytes());
    v.extend_from_slice(&0u32.to_le_bytes());
    v
}

fn ppt9_client_data(entries: &[Vec<u8>]) -> Vec<u8> {
    let atom9 = atom(0x0FAC, 0, &entries.concat());
    let tag = container(0x138A, 0, &[atom(rt::CSTRING, 0, &super::super::utf16("___PPT9")), atom(0x138B, 0, &atom9)]);
    container(rt::CLIENT_DATA, 0, &[container(0x1388, 0, &[tag])])
}

fn bullets(style_bytes: Vec<u8>, entries: &[Vec<u8>]) -> Vec<Option<Bullet>> {
    let kids = vec![
        fsp(1, 2049, 0xA00),
        anchor(100, 100, 200, 600),
        ppt9_client_data(entries),
        text_box(4, TEXT, &[atom(rt::STYLE_TEXT_PROP, 0, &style_bytes)]),
    ];
    let p = crate::import(&file_with(&[ex_obj_list()], &[container(rt::SP_CONTAINER, 0, &kids)])).unwrap();
    let tb = p.slides[0].shapes[0].text.as_ref().unwrap();
    tb.paragraphs.iter().map(|para| para.props.bullet.clone()).collect()
}

fn auto(start_at: u32) -> Option<Bullet> {
    Some(Bullet::AutoNum { scheme: "arabicPeriod".into(), start_at })
}

/// Entries 0 (no numbering), 1..3 = arabicPeriod from 1, 2, 3.
fn entries() -> Vec<Vec<u8>> {
    vec![prop9(0, None), prop9(1, Some((3, 1))), prop9(1, Some((3, 2))), prop9(1, Some((3, 3)))]
}

/// PF runs: "Head\r"(5, off) "One\r"(4, on) "\tmore\r"(6, off) "Two\r"(4, on) "Three"+end(6, on).
/// CF runs: "Head\r" pp9rt 0, "One\r\tmore\r" pp9rt 1, "Two\r" pp9rt 2, "Three"+end pp9rt 3.
/// PF run 3 ("Two") must use entry 2 (start 2) and PF run 4 ("Three") entry 3 (start 3), as
/// PowerPoint draws "1. 2. 3." for this shape.
#[test]
fn numbering_entry_follows_cf_pp9rt_not_pf_run_index() {
    let s = style(&[(5, false), (4, true), (6, false), (4, true), (6, true)], &[(5, 0), (10, 1), (4, 2), (6, 3)]);
    assert_eq!(bullets(s, &entries()), vec![Some(Bullet::None), auto(1), Some(Bullet::None), auto(2), auto(3)]);
}

/// One PF run holding two numbered paragraphs whose CF runs name different entries: each
/// paragraph takes the entry of its own first character's run.
#[test]
fn paragraphs_in_one_pf_run_take_their_own_entry() {
    let s = style(&[(5, false), (4, true), (6, false), (10, true)], &[(5, 0), (10, 1), (4, 2), (6, 3)]);
    assert_eq!(bullets(s, &entries()), vec![Some(Bullet::None), auto(1), Some(Bullet::None), auto(2), auto(3)]);
}
