//! A text run whose `TextCFException` sets no fontStyle has `CFStyle.pp9rt` = 0 ([MS-PPT]
//! 2.9.13): its paragraph takes `StyleTextProp9` entry 0, not the master's bullet. Real agenda
//! slides highlight the current item with a run that carries pp9rt 1; the items before it carry
//! none. PowerPoint numbers every item "I. II. III. ...", both entries being romanUcPeriod from 1.
#![allow(clippy::unwrap_used)]

use deckcraft_model::text::Bullet;

use super::super::{anchor, fsp, text_box};
use super::{ex_obj_list, file_with};
use crate::doc::rt;
use crate::record::build::{atom, container};
use crate::text::tests::pf_bytes;

/// Four items, one PF run with bullets on.
const TEXT: &str = "Background\rObjectives\rMethods\rAppendix";

/// A CF exception with size and, when given, `pp9rt` (mask bits 10-13, fontStyle bits 10-13).
fn cf(pp9rt: Option<u16>) -> Vec<u8> {
    match pp9rt {
        Some(rt9) => {
            let mut v = (0x0002_3C00u32).to_le_bytes().to_vec();
            v.extend_from_slice(&(rt9 << 10).to_le_bytes());
            v.extend_from_slice(&20u16.to_le_bytes());
            v
        }
        None => {
            let mut v = (0x0002_0000u32).to_le_bytes().to_vec();
            v.extend_from_slice(&20u16.to_le_bytes());
            v
        }
    }
}

/// One PF run over the whole text (bullet on), then the CF runs.
fn style(cf_runs: &[(u32, Option<u16>)]) -> Vec<u8> {
    let total = u32::try_from(TEXT.chars().count()).unwrap() + 1;
    let mut s = total.to_le_bytes().to_vec();
    s.extend_from_slice(&0u16.to_le_bytes());
    s.extend_from_slice(&pf_bytes(0, true));
    for &(n, rt9) in cf_runs {
        s.extend_from_slice(&n.to_le_bytes());
        s.extend_from_slice(&cf(rt9));
    }
    s
}

/// `TextPFException9`: fBulletHasAutoNumber 1, scheme 7 (romanUcPeriod) from 1; empty CF9 / SI.
/// These are the bytes the real deck's entries hold.
fn roman_entry() -> Vec<u8> {
    let mut v = ((1u32 << 25) | (1 << 24)).to_le_bytes().to_vec();
    v.extend_from_slice(&1u16.to_le_bytes());
    v.extend_from_slice(&7u16.to_le_bytes());
    v.extend_from_slice(&1i16.to_le_bytes());
    v.extend_from_slice(&0u32.to_le_bytes());
    v.extend_from_slice(&0u32.to_le_bytes());
    v
}

fn ppt9_client_data(entries: &[Vec<u8>]) -> Vec<u8> {
    let atom9 = atom(0x0FAC, 0, &entries.concat());
    let tag = container(0x138A, 0, &[atom(rt::CSTRING, 0, &super::super::utf16("___PPT9")), atom(0x138B, 0, &atom9)]);
    container(rt::CLIENT_DATA, 0, &[container(0x1388, 0, &[tag])])
}

fn bullets(style_bytes: Vec<u8>) -> Vec<Option<Bullet>> {
    let kids = vec![
        fsp(1, 2049, 0xA00),
        anchor(100, 100, 200, 600),
        ppt9_client_data(&[roman_entry(), roman_entry()]),
        text_box(4, TEXT, &[atom(rt::STYLE_TEXT_PROP, 0, &style_bytes)]),
    ];
    let p = crate::import(&file_with(&[ex_obj_list()], &[container(rt::SP_CONTAINER, 0, &kids)])).unwrap();
    let tb = p.slides[0].shapes[0].text.as_ref().unwrap();
    tb.paragraphs.iter().map(|para| para.props.bullet.clone()).collect()
}

fn roman() -> Option<Bullet> {
    Some(Bullet::AutoNum { scheme: "romanUcPeriod".into(), start_at: 1 })
}

/// "Background\rObjectives\r" no pp9rt, "Methods\r" pp9rt 1 (highlighted), "Appendix"+end pp9rt 1.
#[test]
fn items_before_the_first_pp9rt_run_are_numbered_too() {
    let s = style(&[(11, None), (11, None), (8, Some(1)), (9, Some(1))]);
    assert_eq!(bullets(s), vec![roman(); 4]);
}

/// The last agenda slide: only "Appendix" carries pp9rt; all four are numbered, so "Appendix"
/// is IV., not a restarted I.
#[test]
fn only_the_last_item_carries_pp9rt() {
    let s = style(&[(30, None), (9, Some(1))]);
    assert_eq!(bullets(s), vec![roman(); 4]);
}

/// Control: every run carries pp9rt 1 (already numbered today).
#[test]
fn every_run_with_pp9rt_stays_numbered() {
    let s = style(&[(39, Some(1))]);
    assert_eq!(bullets(s), vec![roman(); 4]);
}
