//! Acceptance tests: a PICT drawn with QuickDraw vector opcodes becomes an EMF.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::{be16, direct_2x2, end, header, rect, to_picture};

const EMR_HEADER: u32 = 1;
const EMR_EOF: u32 = 14;
const EMR_CREATEBRUSHINDIRECT: u32 = 39;
const EMR_STRETCHDIBITS: u32 = 81;
const EMR_EXTTEXTOUTW: u32 = 84;

/// Every EMF record as (type, record bytes).
fn records(emf: &[u8]) -> Vec<(u32, &[u8])> {
    let mut out = vec![];
    let mut at = 0;
    while at + 8 <= emf.len() {
        let kind = u32::from_le_bytes(emf[at..at + 4].try_into().unwrap());
        let size = u32::from_le_bytes(emf[at + 4..at + 8].try_into().unwrap()) as usize;
        assert!(size >= 8 && size % 4 == 0 && at + size <= emf.len(), "record {kind} at {at} has size {size}");
        out.push((kind, &emf[at..at + size]));
        at += size;
    }
    assert_eq!(at, emf.len(), "records fill the EMF exactly");
    out
}

/// RGBFgCol red, PaintRect (10,10)-(40,90), TxSize 12, LongText "Hi" at (y 30, x 20).
fn vector_ops(v: &mut Vec<u8>) {
    be16(v, 0x001A);
    for c in [0xFFFFu16, 0, 0] {
        be16(v, c);
    }
    be16(v, 0x0031);
    rect(v, 10, 10, 40, 90);
    be16(v, 0x000D);
    be16(v, 12);
    be16(v, 0x0028);
    be16(v, 30);
    be16(v, 20);
    v.push(2);
    v.extend_from_slice(b"Hi");
}

fn emf_of(pict: &[u8]) -> Vec<u8> {
    let p = to_picture(pict).expect("a picture");
    assert_eq!((p.ext, p.content_type), ("emf", "image/x-emf"));
    p.data
}

#[test]
fn vector_pict_becomes_emf_with_the_rect_and_text() {
    let mut v = header(100, 50);
    vector_ops(&mut v);
    let emf = emf_of(&end(v));
    let recs = records(&emf);
    assert_eq!(recs.first().unwrap().0, EMR_HEADER);
    assert_eq!(&recs.first().unwrap().1[40..44], b" EMF", "dSignature");
    assert_eq!(recs.last().unwrap().0, EMR_EOF);
    // LogBrush: lbStyle (u32), lbColor COLORREF 0x00BBGGRR.
    let red_brush = recs.iter().any(|(k, r)| *k == EMR_CREATEBRUSHINDIRECT && r.len() >= 24 && r[16..20] == [0xFF, 0, 0, 0]);
    assert!(red_brush, "a red solid brush for PaintRect");
    let hi: Vec<u8> = "Hi".encode_utf16().flat_map(u16::to_le_bytes).collect();
    let text = recs.iter().any(|(k, r)| *k == EMR_EXTTEXTOUTW && r.windows(4).any(|w| w == hi.as_slice()));
    assert!(text, "EXTTEXTOUTW with UTF-16 \"Hi\"");
}

#[test]
fn vector_and_bitmap_pict_becomes_emf_with_the_bitmap() {
    let mut v = header(100, 50);
    vector_ops(&mut v);
    direct_2x2(&mut v, 45, 95);
    let emf = emf_of(&end(v));
    assert!(records(&emf).iter().any(|(k, _)| *k == EMR_STRETCHDIBITS), "the bitmap as STRETCHDIBITS");
}

#[test]
fn bitmap_only_pict_stays_a_bmp() {
    let mut v = header(2, 2);
    direct_2x2(&mut v, 0, 0);
    assert_eq!(to_picture(&end(v)).expect("a picture").ext, "bmp");
}

#[test]
fn header_only_pict_is_still_nothing() {
    assert!(to_picture(&end(header(100, 50))).is_none());
}

#[test]
fn truncated_vector_picts_do_not_panic() {
    let mut v = header(100, 50);
    vector_ops(&mut v);
    let full = end(v);
    for keep in 40..full.len() {
        let _ = to_picture(&full[..keep]);
    }
}
