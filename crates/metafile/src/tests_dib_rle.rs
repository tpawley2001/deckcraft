//! Run-length-encoded DIBs (BI_RLE8 / BI_RLE4) decode like uncompressed ones.

use crate::bytes::Bytes;
use crate::dib;

const BLACK: [u8; 4] = [0, 0, 0, 255];
const RED: [u8; 4] = [255, 0, 0, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];

/// A BITMAPINFOHEADER plus a 4-entry palette (black, red, green, blue as RGBQUADs).
fn info(w: i32, h: i32, bpp: u16, comp: u32) -> Vec<u8> {
    let mut v = Vec::new();
    v.extend_from_slice(&40u32.to_le_bytes());
    v.extend_from_slice(&w.to_le_bytes());
    v.extend_from_slice(&h.to_le_bytes());
    v.extend_from_slice(&1u16.to_le_bytes());
    v.extend_from_slice(&bpp.to_le_bytes());
    v.extend_from_slice(&comp.to_le_bytes());
    v.extend_from_slice(&0u32.to_le_bytes()); // biSizeImage
    v.extend_from_slice(&2834i32.to_le_bytes());
    v.extend_from_slice(&2834i32.to_le_bytes());
    v.extend_from_slice(&4u32.to_le_bytes()); // clrUsed
    v.extend_from_slice(&0u32.to_le_bytes());
    for q in [[0u8, 0, 0, 0], [0, 0, 255, 0], [0, 255, 0, 0], [255, 0, 0, 0]] {
        v.extend_from_slice(&q);
    }
    v
}

fn decode(info: &[u8], bits: &[u8]) -> dib::Rgba {
    assert_eq!(dib::info_len(Bytes(info)), Some(info.len()));
    dib::decode(Bytes(info), Bytes(bits), false).expect("RLE DIB decodes")
}

fn px(img: &dib::Rgba, x: usize, y: usize) -> [u8; 4] {
    let o = (y * img.w + x) * 4;
    img.px[o..o + 4].try_into().unwrap()
}

#[test]
fn rle8_encoded_and_absolute_runs_fill_rows_bottom_up() {
    // Bottom row: 3 x index 1, 1 x index 2, end of line.
    // Top row: absolute run of 3 (3, 2, 1) padded to a word, 1 x index 3, end of bitmap.
    let bits = [3, 1, 1, 2, 0, 0, 0, 3, 3, 2, 1, 0, 1, 3, 0, 1];
    let img = decode(&info(4, 2, 8, 1), &bits);
    assert_eq!((img.w, img.h, img.bottom_up), (4, 2, true));
    let top: Vec<_> = (0..4).map(|x| px(&img, x, 0)).collect();
    let bottom: Vec<_> = (0..4).map(|x| px(&img, x, 1)).collect();
    assert_eq!(top, vec![BLUE, GREEN, RED, BLUE]);
    assert_eq!(bottom, vec![RED, RED, RED, GREEN]);
}

#[test]
fn rle4_encoded_run_alternates_high_then_low_nibble() {
    let bits = [4, 0x12, 0, 1];
    let img = decode(&info(4, 1, 4, 2), &bits);
    let row: Vec<_> = (0..4).map(|x| px(&img, x, 0)).collect();
    assert_eq!(row, vec![RED, GREEN, RED, GREEN]);
}

#[test]
fn rle4_absolute_run_reads_nibbles_in_order() {
    // Absolute run of 4 pixels (3, 1, 2, 0) = 2 bytes, already word-aligned.
    let bits = [0, 4, 0x31, 0x20, 0, 1];
    let img = decode(&info(4, 1, 4, 2), &bits);
    let row: Vec<_> = (0..4).map(|x| px(&img, x, 0)).collect();
    assert_eq!(row, vec![BLUE, RED, GREEN, BLACK]);
}

#[test]
fn rle8_delta_moves_right_and_up() {
    // From the bottom-left, move 2 right and 1 up, then 2 x index 3: the top row's last two pixels.
    let bits = [0, 2, 2, 1, 2, 3, 0, 1];
    let img = decode(&info(4, 2, 8, 1), &bits);
    assert_eq!(px(&img, 2, 0), BLUE);
    assert_eq!(px(&img, 3, 0), BLUE);
}

#[test]
fn rle8_runs_past_the_row_end_do_not_wrap_and_truncation_keeps_decoded_pixels() {
    // 6 pixels of index 2 into a 4-wide row, then the stream ends without an end-of-bitmap.
    let bits = [6, 2];
    let img = decode(&info(4, 2, 8, 1), &bits);
    let bottom: Vec<_> = (0..4).map(|x| px(&img, x, 1)).collect();
    assert_eq!(bottom, vec![GREEN; 4]);
    // Nothing spilled into the top row.
    assert!((0..4).all(|x| px(&img, x, 0) != GREEN));
}

#[test]
fn rle_with_unsupported_depth_or_top_down_height_is_refused() {
    // RLE8 at 4 bpp and a top-down RLE8 DIB are not valid.
    assert!(dib::decode(Bytes(&info(4, 1, 4, 1)), Bytes(&[0, 1]), false).is_none());
    assert!(dib::decode(Bytes(&info(4, -1, 8, 1)), Bytes(&[0, 1]), false).is_none());
}
