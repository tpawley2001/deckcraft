//! A picture or texture fill whose `fillBlip` (0x0186) has fComplex set carries its OfficeArtBlip
//! record inline in the FOPT complex data ([MS-ODRAW] 2.3.7.3), as OpenOffice saves table-cell
//! fills, instead of a BStore index: the picture is used, not the solid fallback colour.
#![allow(clippy::unwrap_used)]

use deckcraft_model::{Fill, Presentation};

use super::{MASTER_ID, anchor, drawing, fsp, slide_atom, streams_with_slide};
use crate::doc::rt;
use crate::draw::prop;
use crate::record::build::{atom, container};

const FILLED: u32 = 0x0012_0012;
/// fBid | fComplex on a property id.
const COMPLEX: u16 = 0xC000;
const PNG: &[u8] = b"\x89PNG\r\n\x1a\nINLINE-PNG-BYTES";
const JPEG: &[u8] = b"\xFF\xD8\xFF\xE0INLINE-JPEG-BYTES";

/// An OfficeArtBlip record: 16-byte UID, 1-byte tag, then the file.
fn blip(kind: u16, instance: u16, file: &[u8]) -> Vec<u8> {
    let mut d = vec![0x5A; 16];
    d.push(0xFF);
    d.extend_from_slice(file);
    atom(kind, instance, &d)
}

/// An FOPT with `entries` (id, op) then the `complex` bytes.
fn fopt_cx(entries: &[(u16, u32)], complex: &[u8]) -> Vec<u8> {
    let mut b = vec![];
    for (id, op) in entries {
        b.extend_from_slice(&id.to_le_bytes());
        b.extend_from_slice(&op.to_le_bytes());
    }
    b.extend_from_slice(complex);
    atom(rt::FOPT, u16::try_from(entries.len()).unwrap(), &b)
}

fn import(entries: &[(u16, u32)], complex: &[u8]) -> Presentation {
    let shape = container(rt::SP_CONTAINER, 0, &[fsp(1, 2050, 0xA00), fopt_cx(entries, complex), anchor(800, 800, 4000, 2400)]);
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing(None, &[shape])]);
    let (cu, doc, pics) = streams_with_slide(0xE391_C05F, slide);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

fn shape(p: &Presentation) -> &deckcraft_model::Shape {
    p.slides[0].shapes.first().expect("the shape imports")
}

/// The picture fill's media: (content type, bytes).
fn picture(p: &Presentation) -> (String, Vec<u8>) {
    let f = shape(p).fill.clone().expect("shape fill");
    let Fill::Picture(pf) = f else { panic!("inline fillBlip fell back to {f:?}") };
    let m = p.media(pf.media).expect("the inline picture is stored as media");
    (m.content_type.clone(), m.data.to_vec())
}

fn inline_entries(fill_type: u32, b: &[u8]) -> Vec<(u16, u32)> {
    vec![
        (prop::FILL_TYPE, fill_type),
        (prop::FILL_COLOR, 0x00FF_B800),
        (prop::FILL_BLIP | COMPLEX, u32::try_from(b.len()).unwrap()),
        (prop::FILL_BOOLS, FILLED),
    ]
}

#[test]
fn inline_png_texture_fill() {
    let b = blip(0xF01E, 0x6E0, PNG);
    let p = import(&inline_entries(2, &b), &b);
    assert_eq!(picture(&p), ("image/png".to_string(), PNG.to_vec()));
}

#[test]
fn inline_jpeg_picture_fill() {
    let b = blip(0xF01D, 0x46A, JPEG);
    let p = import(&inline_entries(3, &b), &b);
    assert_eq!(picture(&p), ("image/jpeg".to_string(), JPEG.to_vec()));
}

#[test]
fn complex_property_after_inline_blip_stays_aligned() {
    let b = blip(0xF01D, 0x46A, JPEG);
    let name: Vec<u8> = "Cell\0".encode_utf16().flat_map(u16::to_le_bytes).collect();
    let mut e = inline_entries(3, &b);
    e.push((prop::NAME | 0x8000, u32::try_from(name.len()).unwrap()));
    let mut cx = b.clone();
    cx.extend_from_slice(&name);
    let p = import(&e, &cx);
    assert_eq!(picture(&p).1, JPEG.to_vec());
    assert_eq!(shape(&p).name, "Cell");
}

#[test]
fn undecodable_inline_blip_falls_back_to_solid() {
    let junk = atom(0xF0FF, 0, &[1, 2, 3, 4]);
    let p = import(&inline_entries(3, &junk), &junk);
    let f = shape(&p).fill.clone().expect("shape fill");
    assert!(matches!(f, Fill::Solid { .. }), "expected the solid fallback, got {f:?}");
}

#[test]
fn bstore_index_fill_still_works() {
    // Control: a plain (non-complex) fillBlip 1 is the BStore's first picture.
    let p = import(&[(prop::FILL_TYPE, 3), (prop::FILL_BLIP, 1), (prop::FILL_BOOLS, FILLED)], &[]);
    let f = shape(&p).fill.clone().expect("shape fill");
    assert!(matches!(f, Fill::Picture(_)), "{f:?}");
}
