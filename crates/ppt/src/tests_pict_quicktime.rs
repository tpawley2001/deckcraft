//! Acceptance tests: a PICT holding a QuickTime image without a JPEG inside draws PowerPoint's
//! blank picture box (white fill, black hairline outline over the frame), never the fallback text.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::{be16, be32, end, fake_jpeg, header, to_picture};

const EMR_CREATEPEN: u32 = 38;
const EMR_CREATEBRUSHINDIRECT: u32 = 39;
const EMR_RECTANGLE: u32 = 43;
const EMR_STRETCHDIBITS: u32 = 81;
const TEXT_RECORDS: [u32; 4] = [83, 84, 96, 97];

fn records(emf: &[u8]) -> Vec<(u32, &[u8])> {
    let mut out = vec![];
    let mut at = 0;
    while at + 8 <= emf.len() {
        let kind = u32::from_le_bytes(emf[at..at + 4].try_into().unwrap());
        let size = u32::from_le_bytes(emf[at + 4..at + 8].try_into().unwrap()) as usize;
        assert!(size >= 8 && size.is_multiple_of(4) && at + size <= emf.len(), "record {kind} at {at} has size {size}");
        out.push((kind, &emf[at..at + size]));
        at += size;
    }
    assert_eq!(at, emf.len(), "records fill the EMF exactly");
    out
}

fn le32(r: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(r[at..at + 4].try_into().unwrap())
}

fn le_i32(r: &[u8], at: usize) -> i32 {
    i32::from_le_bytes(r[at..at + 4].try_into().unwrap())
}

/// TxSize 9, LongText at (y 20, x 10): the message QuickTime writers put in front of the image.
fn fallback_text(v: &mut Vec<u8>) {
    be16(v, 0x000D);
    be16(v, 9);
    be16(v, 0x0028);
    be16(v, 20);
    be16(v, 10);
    let msg = b"QuickTime and a TIFF (Uncompressed) decompressor are needed to see this picture.";
    v.push(u8::try_from(msg.len()).unwrap());
    v.extend_from_slice(msg);
    if v.len() % 2 == 1 {
        v.push(0);
    }
}

/// A QuickTime opcode whose data is an image description for `codec` and no JPEG.
fn quicktime(v: &mut Vec<u8>, op: u16, codec: &[u8; 4]) {
    be16(v, op);
    let mut data = vec![0u8; 68]; // version, matrix, matte, mode, srcRect, accuracy, maskSize
    data.extend_from_slice(&86u32.to_be_bytes()); // idSize
    data.extend_from_slice(codec); // cType
    data.extend((0..120u8).map(|i| i.wrapping_mul(13) | 1)); // image bytes, no FF D8 FF
    be32(v, u32::try_from(data.len()).unwrap());
    v.extend_from_slice(&data);
}

/// The blank box: white solid brush, black thin pen, one rectangle over the frame (w x h at 0,0),
/// no text, no bitmap.
fn assert_blank_box(pict: &[u8], w: i32, h: i32) {
    let p = to_picture(pict).expect("a picture, not None");
    assert_eq!((p.ext, p.content_type), ("emf", "image/x-emf"));
    let recs = records(&p.data);
    for (k, _) in &recs {
        assert!(!TEXT_RECORDS.contains(k), "no fallback text: found text record {k}");
        assert_ne!(*k, EMR_STRETCHDIBITS, "no bitmap");
    }
    // LogBrush after ihBrush: lbStyle (0 = BS_SOLID), lbColor.
    let white = recs.iter().any(|(k, r)| *k == EMR_CREATEBRUSHINDIRECT && le32(r, 12) == 0 && le32(r, 16) == 0x00FF_FFFF);
    assert!(white, "a solid white brush");
    // LogPen after ihPen: style, width.x, width.y, color.
    let black = recs.iter().any(|(k, r)| *k == EMR_CREATEPEN && le32(r, 12) & 0xF == 0 && le_i32(r, 16) <= 1 && le32(r, 24) == 0);
    assert!(black, "a solid black hairline pen (width 0 or 1)");
    let boxes: Vec<[i32; 4]> =
        recs.iter().filter(|(k, _)| *k == EMR_RECTANGLE).map(|(_, r)| [le_i32(r, 8), le_i32(r, 12), le_i32(r, 16), le_i32(r, 20)]).collect();
    assert_eq!(boxes.len(), 1, "one rectangle: {boxes:?}");
    let [l, t, r, b] = boxes[0];
    assert_eq!((l, t), (0, 0), "box starts at the frame's top-left: {boxes:?}");
    assert!((w - 1..=w).contains(&r) && (h - 1..=h).contains(&b), "box ends at the frame's bottom-right: {boxes:?}");
}

#[test]
fn tiff_quicktime_with_fallback_text_draws_the_blank_box_not_the_text() {
    let mut v = header(200, 100);
    fallback_text(&mut v);
    quicktime(&mut v, 0x8200, b"tiff");
    assert_blank_box(&end(v), 200, 100);
}

#[test]
fn tiff_quicktime_alone_draws_the_blank_box_not_nothing() {
    let mut v = header(160, 120);
    quicktime(&mut v, 0x8200, b"tiff");
    assert_blank_box(&end(v), 160, 120);
}

#[test]
fn uncompressed_quicktime_and_other_codecs_draw_the_blank_box() {
    for (op, codec) in [(0x8201u16, b"raw "), (0x8200, b"smc "), (0x8200, b"gif ")] {
        let mut v = header(64, 48);
        fallback_text(&mut v);
        quicktime(&mut v, op, codec);
        assert_blank_box(&end(v), 64, 48);
    }
}

#[test]
fn text_only_pict_still_draws_its_text() {
    let mut v = header(200, 100);
    fallback_text(&mut v);
    let p = to_picture(&end(v)).expect("a picture");
    assert_eq!(p.ext, "emf");
    assert!(records(&p.data).iter().any(|(k, _)| TEXT_RECORDS.contains(k)), "a PICT without QuickTime keeps its text");
}

/// A QuickTime opcode whose data is a 'jpeg' image description followed by a JPEG.
fn quicktime_jpeg(v: &mut Vec<u8>) {
    be16(v, 0x8200);
    let mut data = vec![0u8; 68];
    data.extend_from_slice(&86u32.to_be_bytes());
    data.extend_from_slice(b"jpeg");
    data.extend_from_slice(&[0; 82]);
    data.extend_from_slice(&fake_jpeg());
    be32(v, u32::try_from(data.len()).unwrap());
    v.extend_from_slice(&data);
}

#[test]
fn jpeg_quicktime_draws_the_blank_box_not_the_jpeg() {
    let mut v = header(120, 90);
    quicktime_jpeg(&mut v);
    assert_blank_box(&end(v), 120, 90);
}

#[test]
fn jpeg_quicktime_with_fallback_text_draws_the_blank_box() {
    let mut v = header(200, 100);
    fallback_text(&mut v);
    quicktime_jpeg(&mut v);
    assert_blank_box(&end(v), 200, 100);
}
