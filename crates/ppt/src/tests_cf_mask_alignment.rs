//! TextCFException ([MS-PPT] 2.9.11): fontStyle is present when any of mask bits 0-15 is set
//! (PowerPoint writes masks with only reserved bits 14/15 and still stores the word), and the
//! trailing pp10ext / newEATypeface / csTypeface / pp11ext fields are skipped, so the next
//! character run stays aligned.

use super::*;
use crate::record::build::*;

fn le32(v: u32) -> Vec<u8> {
    v.to_le_bytes().to_vec()
}
fn le16(v: u16) -> Vec<u8> {
    v.to_le_bytes().to_vec()
}

/// A text block "abcdefgh" (one paragraph) with the given character-run bytes.
fn block_with_char_runs(cf_runs: &[u8]) -> TextBlock {
    let chars: Vec<u8> = "abcdefgh".encode_utf16().flat_map(u16::to_le_bytes).collect();
    let mut style = [le32(9), le16(0), le32(0)].concat(); // one PF run, empty mask
    style.extend_from_slice(cf_runs);
    let recs = [atom(rt::TEXT_HEADER, 0, &1u32.to_le_bytes()), atom(rt::TEXT_CHARS, 0, &chars), atom(rt::STYLE_TEXT_PROP, 0, &style)].concat();
    read_block(crate::record::Records::new(&recs)).unwrap()
}

/// Run 2: italic + size 20.
fn italic_20(n: u32) -> Vec<u8> {
    [le32(n), le32(0x0002_0002), le16(0x0002), le16(20)].concat()
}

#[test]
fn reserved_bit_15_alone_still_carries_font_style() {
    // Run 1 (4 chars): mask = bit 15 + size; fontStyle 0x0000 then size 14 (the real-deck shape).
    let run1 = [le32(4), le32(0x0002_8000), le16(0), le16(14)].concat();
    let b = block_with_char_runs(&[run1, italic_20(5)].concat());
    assert_eq!(b.char_runs.len(), 2, "{:?}", b.char_runs);
    assert_eq!((b.char_runs[0].0, b.char_runs[0].1.size), (4, Some(14)));
    assert_eq!((b.char_runs[1].0, b.char_runs[1].1.italic, b.char_runs[1].1.size), (5, Some(true), Some(20)));
}

#[test]
fn reserved_bit_14_alone_still_carries_font_style() {
    let run1 = [le32(4), le32(0x0002_4000), le16(0), le16(14)].concat();
    let b = block_with_char_runs(&[run1, italic_20(5)].concat());
    assert_eq!(b.char_runs.len(), 2, "{:?}", b.char_runs);
    assert_eq!(b.char_runs[0].1.size, Some(14));
    assert_eq!(b.char_runs[1].1.italic, Some(true));
    // Reserved bits set no style flags.
    assert_eq!((b.char_runs[0].1.bold, b.char_runs[0].1.italic), (None, None));
}

#[test]
fn pp10ext_new_ea_cs_and_pp11ext_fields_are_skipped() {
    // Run 1: size + pp10ext (bit 20) + newEATypeface (24) + csTypeface (25) + pp11ext (26).
    let mask = 0x0002_0000 | 1 << 20 | 1 << 24 | 1 << 25 | 1 << 26;
    let run1 = [le32(4), le32(mask), le16(18), le32(0x1234_5678), le16(3), le16(4), le32(0xDEAD_BEEF)].concat();
    let b = block_with_char_runs(&[run1, italic_20(5)].concat());
    assert_eq!(b.char_runs.len(), 2, "{:?}", b.char_runs);
    assert_eq!(b.char_runs[0].1.size, Some(18));
    assert_eq!((b.char_runs[1].1.italic, b.char_runs[1].1.size), (Some(true), Some(20)));
}

#[test]
fn documented_font_style_bits_are_unchanged() {
    let cf = read_cf(&mut Cursor::new(&[le32(0x0002_0001), le16(1), le16(24)].concat())).unwrap();
    assert_eq!((cf.bold, cf.size), (Some(true), Some(24)));
    // No low bits: no fontStyle word.
    let cf = read_cf(&mut Cursor::new(&[le32(0x0002_0000), le16(24)].concat())).unwrap();
    assert_eq!(cf.size, Some(24));
}
