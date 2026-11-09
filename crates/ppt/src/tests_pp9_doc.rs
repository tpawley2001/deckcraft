//! Document-level `___PPT9` data ([MS-PPT] `PP9DocBinaryTagExtension`): master numbering from
//! `TextMasterStyle9Atom` (0x0FAD) and picture bullets from `BlipCollection9Container` (0x07F8)
//! referenced by `TextPFException9.bulletBlipRef`.
#![allow(clippy::unwrap_used)]

use deckcraft_model::text::Bullet;

use super::super::{anchor, fsp, text_box, utf16};
use super::{ex_obj_list, file_with};
use crate::doc::rt;
use crate::record::build::{atom, container};
use crate::text::tests::{cf_bytes, pf_bytes};

const TEXT: &str = "One\rTwo\rThree";
/// Text type of `text_box(4, ..)`: Other.
const OTHER: u16 = 4;
/// Arbitrary image bytes standing for a PNG (the import doesn't decode it).
const PNG: &[u8] = b"\x89PNG\r\n\x1a\nbullet-picture-bytes";

/// Three PF runs (bullets on per `on`) and one CF run.
fn style(on: [bool; 3]) -> Vec<u8> {
    let mut s = vec![];
    for (n, b) in [4u32, 4, 6].into_iter().zip(on) {
        s.extend_from_slice(&n.to_le_bytes());
        s.extend_from_slice(&0u16.to_le_bytes());
        s.extend_from_slice(&pf_bytes(0, b));
    }
    s.extend_from_slice(&14u32.to_le_bytes());
    s.extend_from_slice(&cf_bytes(false, 0, 24, [0, 0, 0]));
    s
}

/// A `TextPFException9` (blip ref bit 23, has-auto bit 25, scheme bit 24) and an empty
/// `TextCFException9`.
fn pf9_cf9(blip: Option<i16>, has_auto: Option<u16>, scheme: Option<(u16, i16)>) -> Vec<u8> {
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
    v.extend_from_slice(&0u32.to_le_bytes());
    v
}

/// A shape-level `StyleTextProp9` entry: PF9 + CF9 + empty SI.
fn prop9(blip: Option<i16>, has_auto: Option<u16>, scheme: Option<(u16, i16)>) -> Vec<u8> {
    let mut v = pf9_cf9(blip, has_auto, scheme);
    v.extend_from_slice(&0u32.to_le_bytes());
    v
}

fn ppt9_client_data(entries: &[Vec<u8>]) -> Vec<u8> {
    let blob = atom(0x138B, 0, &atom(0x0FAC, 0, &entries.concat()));
    let tag = container(0x138A, 0, &[atom(rt::CSTRING, 0, &utf16("___PPT9")), blob]);
    container(rt::CLIENT_DATA, 0, &[container(0x1388, 0, &[tag])])
}

/// A `BlipEntityAtom` holding a PNG blip (one UID).
fn png_entity(data: &[u8]) -> Vec<u8> {
    let mut blip = vec![0x11u8; 16]; // rgbUid1
    blip.push(0xFF); // tag
    blip.extend_from_slice(data);
    let mut e = vec![6u8, 0];
    e.extend(atom(0xF01E, 0x6E0, &blip));
    atom(0x07F9, 0, &e)
}

/// `TextMasterStyle9Atom` for text type `instance` with the given levels (PF9 + CF9 each).
fn master9(instance: u16, levels: &[Vec<u8>]) -> Vec<u8> {
    let mut d = u16::try_from(levels.len()).unwrap().to_le_bytes().to_vec();
    for (i, l) in levels.iter().enumerate() {
        if instance >= 5 {
            d.extend_from_slice(&u16::try_from(i).unwrap().to_le_bytes());
        }
        d.extend_from_slice(l);
    }
    atom(0x0FAD, instance, &d)
}

/// `DocInfoListContainer` > `DocProgTagsContainer` > "___PPT9" tag whose blob holds `records`.
fn doc_ppt9(records: &[Vec<u8>]) -> Vec<u8> {
    let blob = atom(0x138B, 0, &records.concat());
    let tag = container(0x138A, 0, &[atom(rt::CSTRING, 0, &utf16("___PPT9")), blob]);
    container(0x07D0, 0, &[container(0x1388, 0, &[tag])])
}

fn import(doc: Option<Vec<u8>>, client_data: Option<Vec<u8>>, on: [bool; 3]) -> deckcraft_model::Presentation {
    let mut kids = vec![fsp(1, 2049, 0xA00), anchor(100, 100, 200, 600)];
    kids.extend(client_data);
    kids.push(text_box(4, TEXT, &[atom(rt::STYLE_TEXT_PROP, 0, &style(on))]));
    let shape = container(rt::SP_CONTAINER, 0, &kids);
    let mut extra = vec![ex_obj_list()];
    extra.extend(doc);
    crate::import(&file_with(&extra, &[shape])).unwrap()
}

fn bullets(p: &deckcraft_model::Presentation) -> Vec<Bullet> {
    let tb = p.slides[0].shapes[0].text.as_ref().unwrap();
    tb.paragraphs.iter().map(|para| para.props.bullet.clone().unwrap_or(Bullet::None)).collect()
}

fn auto(scheme: &str, start_at: u32) -> Bullet {
    Bullet::AutoNum { scheme: scheme.into(), start_at }
}

fn dot() -> Bullet {
    Bullet::Char { char: "\u{2022}".into() }
}

/// The master's "other" style numbers level 1 with "a)" from 3: bulleted paragraphs inherit it,
/// unbulleted ones don't.
#[test]
fn master_level_numbering_is_inherited() {
    let doc = doc_ppt9(&[master9(OTHER, &[pf9_cf9(None, Some(1), Some((9, 3)))])]);
    let p = import(Some(doc), None, [true, true, false]);
    assert_eq!(bullets(&p), vec![auto("alphaLcParenR", 3), auto("alphaLcParenR", 3), Bullet::None]);
}

/// A shape-level entry overrides the master field by field: has-auto 0 turns numbering off for
/// its run; a scheme-only entry keeps the master's has-auto.
#[test]
fn shape_level_overrides_master_field_by_field() {
    let doc = doc_ppt9(&[master9(OTHER, &[pf9_cf9(None, Some(1), Some((9, 3)))])]);
    let cd = ppt9_client_data(&[prop9(None, Some(0), None), prop9(None, None, Some((7, 1))), prop9(None, None, None)]);
    let p = import(Some(doc), Some(cd), [true, true, true]);
    assert_eq!(bullets(&p), vec![dot(), auto("romanUcPeriod", 1), auto("alphaLcParenR", 3)]);
}

/// A master style for another text type doesn't apply.
#[test]
fn master_style_of_other_text_type_is_ignored() {
    let doc = doc_ppt9(&[master9(1, &[pf9_cf9(None, Some(1), Some((9, 3)))])]);
    let p = import(Some(doc), None, [true, true, true]);
    assert_eq!(bullets(&p), vec![dot(); 3]);
}

/// bulletBlipRef 1 picks the second picture of the collection; the picture is added once.
#[test]
fn picture_bullet_from_blip_collection() {
    let other = b"\x89PNGother".to_vec();
    let doc = doc_ppt9(&[container(0x07F8, 0, &[png_entity(&other), png_entity(PNG)])]);
    let cd = ppt9_client_data(&[prop9(Some(1), None, None), prop9(Some(1), Some(1), Some((3, 1))), prop9(Some(-1), None, None)]);
    let p = import(Some(doc), Some(cd), [true, true, true]);
    let b = bullets(&p);
    let Bullet::Picture { media } = b[0] else { panic!("{b:?}") };
    assert_eq!(b[1], Bullet::Picture { media }, "a picture wins over auto-numbering");
    assert_eq!(b[2], dot(), "-1 is no picture");
    let item = p.media.iter().find(|m| m.id == media).unwrap();
    assert_eq!(&*item.data, PNG);
    assert_eq!(item.content_type, "image/png");
    assert_eq!(p.media.iter().filter(|m| &*m.data == PNG).count(), 1);
}

/// A blip ref past the end, or without any collection, falls back to the character bullet.
#[test]
fn missing_picture_falls_back() {
    let doc = doc_ppt9(&[container(0x07F8, 0, &[png_entity(PNG)])]);
    let cd = ppt9_client_data(&[prop9(Some(5), None, None), prop9(Some(5), None, None), prop9(Some(5), None, None)]);
    assert_eq!(bullets(&import(Some(doc), Some(cd.clone()), [true; 3])), vec![dot(); 3]);
    assert_eq!(bullets(&import(None, Some(cd), [true; 3])), vec![dot(); 3]);
}

/// A truncated master atom or blip entity is ignored without failing the import.
#[test]
fn truncated_records_are_ignored() {
    let doc = doc_ppt9(&[atom(0x0FAD, OTHER, &[1, 0, 0, 0]), container(0x07F8, 0, &[atom(0x07F9, 0, &[6, 0, 1])])]);
    let cd = ppt9_client_data(&[prop9(Some(0), None, None), prop9(None, None, None), prop9(None, None, None)]);
    assert_eq!(bullets(&import(Some(doc), Some(cd), [true; 3])), vec![dot(); 3]);
}
