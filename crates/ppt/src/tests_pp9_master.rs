//! Master-level `___PPT9` data ([MS-PPT] `PP9MasterBinaryTagExtension`): PowerPoint 2000-2003 files
//! keep the per-level `TextMasterStyle9Atom` (0x0FAD) records in the main master's own programmable
//! tags (`MainMasterContainer` > `ProgTags` 0x1388 > "___PPT9" tag), while the picture-bullet images
//! (`BlipCollection9Container` 0x07F8) stay in the document's tag. A slide's bulleted paragraphs take
//! the picture bullet / numbering of their master's level styles.
#![allow(clippy::unwrap_used)]

use deckcraft_model::text::Bullet;

use super::super::{anchor, drawing, fsp, le32, slide_atom, streams, text_box, utf16};
use super::ex_obj_list;
use crate::doc::rt;
use crate::record::Rec;
use crate::record::build::{atom, container};
use crate::text::tests::{cf_bytes, pf_bytes};

const TEXT: &str = "One\rTwo\rThree";
/// Text type of `text_box(4, ..)`: Other.
const OTHER: u16 = 4;
/// Arbitrary image bytes standing for a PNG (the import doesn't decode it).
const PNG: &[u8] = b"\x89PNG\r\n\x1a\nmaster-bullet-picture";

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

/// A "___PPT9" `ProgTags` container whose tag blob holds `records`.
fn ppt9_tags(records: &[Vec<u8>]) -> Vec<u8> {
    let blob = atom(0x138B, 0, &records.concat());
    let tag = container(0x138A, 0, &[atom(rt::CSTRING, 0, &utf16("___PPT9")), blob]);
    container(0x1388, 0, &[tag])
}

fn ppt9_client_data(entries: &[Vec<u8>]) -> Vec<u8> {
    let blob = atom(0x138B, 0, &atom(0x0FAC, 0, &entries.concat()));
    let tag = container(0x138A, 0, &[atom(rt::CSTRING, 0, &utf16("___PPT9")), blob]);
    container(rt::CLIENT_DATA, 0, &[container(0x1388, 0, &[tag])])
}

/// A `BlipEntityAtom` holding a PNG blip (one UID).
fn png_entity(data: &[u8]) -> Vec<u8> {
    let mut blip = vec![0x22u8; 16]; // rgbUid1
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

/// The `super::super::streams` deck with `doc_extra` appended to the document container,
/// `master_extra` appended to the main master container (as its direct children, where
/// PowerPoint writes its `ProgTags`) and `shapes` on the slide.
fn file_with(doc_extra: &[Vec<u8>], master_extra: &[Vec<u8>], shapes: &[Vec<u8>]) -> Vec<u8> {
    let (cu, doc, pics) = streams(0xE391_C05F);
    let parts: Vec<Rec> = crate::record::Records::new(&doc).collect();
    assert_eq!(parts[1].kind, rt::MAIN_MASTER, "the streams deck's second record is its main master");
    let mut kids = vec![parts[0].data.to_vec()];
    kids.extend_from_slice(doc_extra);
    let document = container(rt::DOCUMENT, 0, &kids);
    let mut mkids = vec![parts[1].data.to_vec()];
    mkids.extend_from_slice(master_extra);
    let master = container(parts[1].kind, parts[1].instance, &mkids);
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, super::super::MASTER_ID, 0x7), drawing(None, shapes)]);
    let raw = |r: &Rec| doc[r.offset..r.offset + 8 + r.data.len()].to_vec();
    let mut stream = vec![];
    let mut offsets = vec![];
    for part in [document, master, slide, raw(&parts[3])] {
        offsets.push(stream.len() as u32);
        stream.extend_from_slice(&part);
    }
    let dir_at = stream.len() as u32;
    let mut dir = vec![1u32 | (4 << 20)];
    dir.extend_from_slice(&offsets);
    stream.extend_from_slice(&atom(rt::PERSIST_DIRECTORY, 0, &le32(&dir)));
    let edit_at = stream.len() as u32;
    let mut edit = le32(&[0, 0x0300_03F4, 0, dir_at, 1, 5]);
    edit.extend_from_slice(&[0; 4]);
    stream.extend_from_slice(&atom(rt::USER_EDIT, 0, &edit));
    let mut cu = cu;
    cu[16..20].copy_from_slice(&edit_at.to_le_bytes());
    crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &stream), ("Pictures", &pics)])
}

/// Imports the deck: `doc9` / `master9s` are the records of the document's and the master's
/// "___PPT9" tags (no tag when empty).
fn import(doc9: &[Vec<u8>], master9s: &[Vec<u8>], client_data: Option<Vec<u8>>, on: [bool; 3]) -> deckcraft_model::Presentation {
    let mut kids = vec![fsp(1, 2049, 0xA00), anchor(100, 100, 200, 600)];
    kids.extend(client_data);
    kids.push(text_box(u32::from(OTHER), TEXT, &[atom(rt::STYLE_TEXT_PROP, 0, &style(on))]));
    let shape = container(rt::SP_CONTAINER, 0, &kids);
    let mut doc_extra = vec![ex_obj_list()];
    if !doc9.is_empty() {
        doc_extra.push(container(0x07D0, 0, &[ppt9_tags(doc9)]));
    }
    let master_extra: Vec<Vec<u8>> = if master9s.is_empty() { vec![] } else { vec![ppt9_tags(master9s)] };
    crate::import(&file_with(&doc_extra, &master_extra, &[shape])).unwrap()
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

/// As PowerPoint 2003 writes it: the picture in the document's blip collection, the level style
/// pointing at it (bulletBlipRef 0, hasAutoNumber 0, scheme 3 from 1) in the master's tag. Bulleted
/// paragraphs draw the picture; the unbulleted one stays without a bullet.
#[test]
fn master_tag_picture_bullet() {
    let doc9 = [container(0x07F8, 0, &[png_entity(PNG)])];
    let m9 = [master9(OTHER, &[pf9_cf9(Some(0), Some(0), Some((3, 1)))])];
    let p = import(&doc9, &m9, None, [true, true, false]);
    let b = bullets(&p);
    let Bullet::Picture { media } = b[0] else { panic!("{b:?}") };
    assert_eq!(b[1], Bullet::Picture { media });
    assert_eq!(b[2], Bullet::None);
    let item = p.media.iter().find(|m| m.id == media).unwrap();
    assert_eq!(&*item.data, PNG);
}

/// Master-tag numbering applies without any document-level master style.
#[test]
fn master_tag_numbering() {
    let m9 = [master9(OTHER, &[pf9_cf9(None, Some(1), Some((9, 3)))])];
    let p = import(&[], &m9, None, [true, true, false]);
    assert_eq!(bullets(&p), vec![auto("alphaLcParenR", 3), auto("alphaLcParenR", 3), Bullet::None]);
}

/// The slide's master's style wins over a document-level one for the same text type.
#[test]
fn master_tag_wins_over_document_tag() {
    let doc9 = [master9(OTHER, &[pf9_cf9(None, Some(1), Some((9, 3)))])];
    let m9 = [master9(OTHER, &[pf9_cf9(None, Some(1), Some((7, 1)))])];
    let p = import(&doc9, &m9, None, [true; 3]);
    assert_eq!(bullets(&p), vec![auto("romanUcPeriod", 1); 3]);
}

/// A document-level style still applies when the master's tag has none for that text type.
#[test]
fn document_tag_is_the_fallback() {
    let doc9 = [master9(OTHER, &[pf9_cf9(None, Some(1), Some((9, 3)))])];
    let m9 = [master9(1, &[pf9_cf9(None, Some(1), Some((7, 1)))])];
    let p = import(&doc9, &m9, None, [true; 3]);
    assert_eq!(bullets(&p), vec![auto("alphaLcParenR", 3); 3]);
}

/// Shape-level `StyleTextProp9` entries still override the master's tag field by field.
#[test]
fn shape_level_overrides_master_tag() {
    let doc9 = [container(0x07F8, 0, &[png_entity(PNG)])];
    let m9 = [master9(OTHER, &[pf9_cf9(Some(0), None, None)])];
    let cd = ppt9_client_data(&[prop9(Some(-1), None, None), prop9(None, None, None), prop9(None, None, None)]);
    let p = import(&doc9, &m9, Some(cd), [true; 3]);
    let b = bullets(&p);
    assert_eq!(b[0], dot(), "-1 turns the master's picture off");
    assert!(matches!(b[1], Bullet::Picture { .. }), "{b:?}");
    assert!(matches!(b[2], Bullet::Picture { .. }), "{b:?}");
}
