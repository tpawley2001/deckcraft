//! Numbered paragraphs: `StyleTextProp9Atom` (0x0FAC, [MS-PPT] 2.9.? StyleTextProp9) in the
//! `___PPT9` programmable binary tag of a shape's client data. Its `TextPFException9` carries
//! `fBulletHasAutoNumber` and `bulletAutoNumberScheme` (scheme + start number).
#![allow(clippy::unwrap_used)]

use deckcraft_model::text::Bullet;

use super::super::{anchor, fsp, text_box, utf16};
use super::{ex_obj_list, file_with};
use crate::doc::rt;
use crate::record::build::{atom, container};
use crate::text::tests::{cf_bytes, pf_bytes};

const TEXT: &str = "One\rTwo\rThree";

/// `StyleTextPropAtom`: three PF runs (one per paragraph, bullets on) and one CF run.
fn style() -> Vec<u8> {
    let mut s = vec![];
    for n in [4u32, 4, 6] {
        s.extend_from_slice(&n.to_le_bytes());
        s.extend_from_slice(&0u16.to_le_bytes());
        s.extend_from_slice(&pf_bytes(0, true));
    }
    s.extend_from_slice(&14u32.to_le_bytes());
    s.extend_from_slice(&cf_bytes(false, 0, 24, [0, 0, 0]));
    s
}

/// One `StyleTextProp9`: a `TextPFException9` with the given fields, then an empty
/// `TextCFException9` and an empty `TextSIException` (masks 0).
/// `has_auto`: fBulletHasAutoNumber (mask bit 25); `scheme`: (scheme, startNum) (mask bit 24).
fn prop9(blip: Option<i16>, has_auto: Option<u16>, scheme: Option<(u16, i16)>) -> Vec<u8> {
    let mut masks = 0u32;
    let mut tail = vec![];
    if let Some(b) = blip {
        masks |= 1 << 23;
        tail.extend_from_slice(&b.to_le_bytes());
    }
    if let Some(h) = has_auto {
        masks |= 1 << 25;
        tail.extend_from_slice(&h.to_le_bytes());
    }
    if let Some((s, start)) = scheme {
        masks |= 1 << 24;
        tail.extend_from_slice(&s.to_le_bytes());
        tail.extend_from_slice(&start.to_le_bytes());
    }
    let mut v = masks.to_le_bytes().to_vec();
    v.extend_from_slice(&tail);
    v.extend_from_slice(&0u32.to_le_bytes()); // TextCFException9 masks
    v.extend_from_slice(&0u32.to_le_bytes()); // TextSIException masks
    v
}

/// Client data holding `ShapeProgTagsContainer` > `ShapeProgBinaryTagContainer` ("___PPT9")
/// > `BinaryTagDataBlob` > `StyleTextProp9Atom` with the given entries.
fn ppt9_client_data(entries: &[Vec<u8>]) -> Vec<u8> {
    let atom9 = atom(0x0FAC, 0, &entries.concat());
    let blob = atom(0x138B, 0, &atom9);
    let tag = container(0x138A, 0, &[atom(rt::CSTRING, 0, &utf16("___PPT9")), blob]);
    container(rt::CLIENT_DATA, 0, &[container(0x1388, 0, &[tag])])
}

fn bullets(client_data: Option<Vec<u8>>) -> Vec<Option<Bullet>> {
    let mut kids = vec![fsp(1, 2049, 0xA00), anchor(100, 100, 200, 600)];
    kids.extend(client_data);
    kids.push(text_box(4, TEXT, &[atom(rt::STYLE_TEXT_PROP, 0, &style())]));
    let shape = container(rt::SP_CONTAINER, 0, &kids);
    let p = crate::import(&file_with(&[ex_obj_list()], &[shape])).unwrap();
    let tb = p.slides[0].shapes[0].text.as_ref().unwrap();
    tb.paragraphs.iter().map(|para| para.props.bullet.clone()).collect()
}

fn auto(scheme: &str, start_at: u32) -> Option<Bullet> {
    Some(Bullet::AutoNum { scheme: scheme.into(), start_at })
}

fn dot() -> Option<Bullet> {
    Some(Bullet::Char { char: "\u{2022}".into() })
}

/// Guard: without PP9 data, bullets stay character bullets.
#[test]
fn without_ppt9_bullets_stay_characters() {
    assert_eq!(bullets(None), vec![dot(), dot(), dot()]);
}

/// Each `StyleTextProp9` entry applies to the paragraphs of the PF run with the same index.
#[test]
fn auto_number_with_scheme_and_start_per_paragraph() {
    let cd = ppt9_client_data(&[prop9(None, Some(1), Some((3, 1))), prop9(None, Some(1), Some((3, 1))), prop9(None, Some(0), None)]);
    assert_eq!(bullets(Some(cd)), vec![auto("arabicPeriod", 1), auto("arabicPeriod", 1), dot()]);
}

/// The start number is kept (startNum 5 -> "5.").
#[test]
fn start_number_is_kept() {
    let cd = ppt9_client_data(&[prop9(None, Some(1), Some((7, 5))), prop9(None, Some(1), Some((7, 5))), prop9(None, Some(1), Some((7, 5)))]);
    assert_eq!(bullets(Some(cd)), vec![auto("romanUcPeriod", 5); 3]);
}

/// fBulletHasAutoNumber without a scheme numbers with the default scheme (arabicPeriod, from 1).
#[test]
fn auto_number_without_scheme_uses_arabic_period() {
    let cd = ppt9_client_data(&[prop9(None, Some(1), None), prop9(None, Some(1), None), prop9(None, Some(1), None)]);
    assert_eq!(bullets(Some(cd)), vec![auto("arabicPeriod", 1); 3]);
}

/// A bulletBlipRef field before the auto-number fields is skipped correctly (real decks write
/// masks 0x02800000 with bulletBlipRef = -1, measured from the corpus).
#[test]
fn blip_ref_before_auto_number_is_skipped() {
    let cd = ppt9_client_data(&[prop9(Some(-1), Some(1), Some((0, 1))), prop9(Some(-1), Some(1), Some((1, 2))), prop9(Some(-1), Some(0), None)]);
    assert_eq!(bullets(Some(cd)), vec![auto("alphaLcPeriod", 1), auto("alphaUcPeriod", 2), dot()]);
}

/// TextAutoNumberScheme values 0-15 map to the DrawingML schemes ([MS-PPT] TextAutoNumberSchemeEnum).
#[test]
fn scheme_table() {
    let table = [
        (0, "alphaLcPeriod"),
        (1, "alphaUcPeriod"),
        (2, "arabicParenR"),
        (3, "arabicPeriod"),
        (4, "romanLcParenBoth"),
        (5, "romanLcParenR"),
        (6, "romanLcPeriod"),
        (7, "romanUcPeriod"),
        (8, "alphaLcParenBoth"),
        (9, "alphaLcParenR"),
        (10, "alphaUcParenBoth"),
        (11, "alphaUcParenR"),
        (12, "arabicParenBoth"),
        (13, "arabicPlain"),
        (14, "romanUcParenBoth"),
        (15, "romanUcParenR"),
    ];
    for (n, name) in table {
        let e = prop9(None, Some(1), Some((n, 1)));
        let cd = ppt9_client_data(&[e.clone(), e.clone(), e]);
        assert_eq!(bullets(Some(cd)), vec![auto(name, 1); 3], "scheme {n}");
    }
}

/// Paragraphs with bullets off stay unbulleted even if PP9 says auto-number.
#[test]
fn bullets_off_ignores_auto_number() {
    // Rebuild the style with bullets off for every paragraph.
    let mut s = vec![];
    for n in [4u32, 4, 6] {
        s.extend_from_slice(&n.to_le_bytes());
        s.extend_from_slice(&0u16.to_le_bytes());
        s.extend_from_slice(&pf_bytes(0, false));
    }
    s.extend_from_slice(&14u32.to_le_bytes());
    s.extend_from_slice(&cf_bytes(false, 0, 24, [0, 0, 0]));
    let e = prop9(None, Some(1), Some((3, 1)));
    let kids = vec![
        fsp(1, 2049, 0xA00),
        anchor(100, 100, 200, 600),
        ppt9_client_data(&[e.clone(), e.clone(), e]),
        text_box(4, TEXT, &[atom(rt::STYLE_TEXT_PROP, 0, &s)]),
    ];
    let p = crate::import(&file_with(&[ex_obj_list()], &[container(rt::SP_CONTAINER, 0, &kids)])).unwrap();
    let tb = p.slides[0].shapes[0].text.as_ref().unwrap();
    for para in &tb.paragraphs {
        assert_eq!(para.props.bullet, Some(Bullet::None));
    }
}

/// A truncated StyleTextProp9Atom does not fail the import (entries parsed so far apply).
#[test]
fn truncated_atom_is_tolerated() {
    let mut e = prop9(None, Some(1), Some((3, 1)));
    let mut second = prop9(None, Some(1), Some((3, 1)));
    second.truncate(5);
    e.extend_from_slice(&second);
    let atom9 = atom(0x0FAC, 0, &e);
    let tag = container(0x138A, 0, &[atom(rt::CSTRING, 0, &utf16("___PPT9")), atom(0x138B, 0, &atom9)]);
    let cd = container(rt::CLIENT_DATA, 0, &[container(0x1388, 0, &[tag])]);
    assert_eq!(bullets(Some(cd)), vec![auto("arabicPeriod", 1), dot(), dot()]);
}
