//! Acceptance tests for PICT decoding (`pict::to_picture`) and the 0xF01C blip arm.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::to_picture;
use crate::record::Rec;

#[path = "tests_pict_pixpat.rs"]
mod pixpat;

#[path = "tests_pict_ext_header.rs"]
mod ext_header;

fn be16(v: &mut Vec<u8>, x: u16) {
    v.extend_from_slice(&x.to_be_bytes());
}
fn be32(v: &mut Vec<u8>, x: u32) {
    v.extend_from_slice(&x.to_be_bytes());
}
fn rect(v: &mut Vec<u8>, top: i16, left: i16, bottom: i16, right: i16) {
    for x in [top, left, bottom, right] {
        v.extend_from_slice(&x.to_be_bytes());
    }
}

/// picSize, picFrame, version 2 opcode, header opcode.
fn header(w: i16, h: i16) -> Vec<u8> {
    let mut v = vec![];
    be16(&mut v, 0);
    rect(&mut v, 0, 0, h, w);
    be16(&mut v, 0x0011);
    be16(&mut v, 0x02FF);
    be16(&mut v, 0x0C00);
    v.extend_from_slice(&[0; 24]);
    v
}

fn end(mut v: Vec<u8>) -> Vec<u8> {
    if v.len() % 2 == 1 {
        v.push(0);
    }
    be16(&mut v, 0x00FF);
    v
}

/// rowBytes .. pmReserved of a PixMap with bounds (0, 0, h, w).
#[allow(clippy::too_many_arguments)]
fn pixmap(v: &mut Vec<u8>, row_bytes: u16, w: i16, h: i16, pack_type: u16, pixel_type: u16, pixel_size: u16, cmp_count: u16, cmp_size: u16) {
    be16(v, row_bytes | 0x8000);
    rect(v, 0, 0, h, w);
    be16(v, 0); // pmVersion
    be16(v, pack_type);
    be32(v, 0); // packSize
    be32(v, 0x0048_0000);
    be32(v, 0x0048_0000);
    be16(v, pixel_type);
    be16(v, pixel_size);
    be16(v, cmp_count);
    be16(v, cmp_size);
    be32(v, 0);
    be32(v, 0);
    be32(v, 0);
}

/// src = bounds, dst at (top, left), mode copy.
fn src_dst(v: &mut Vec<u8>, w: i16, h: i16, top: i16, left: i16) {
    rect(v, 0, 0, h, w);
    rect(v, top, left, top + h, left + w);
    be16(v, 0);
}

/// A 2x2 32-bit DirectBitsRect, unpacked (packType 1): red, green / blue, white.
fn direct_2x2(v: &mut Vec<u8>, top: i16, left: i16) {
    be16(v, 0x009A);
    be32(v, 0x0000_00FF);
    pixmap(v, 8, 2, 2, 1, 16, 32, 3, 8);
    src_dst(v, 2, 2, top, left);
    v.extend_from_slice(&[0, 255, 0, 0, 0, 0, 255, 0]);
    v.extend_from_slice(&[0, 0, 0, 255, 0, 255, 255, 255]);
}

/// A minimal BMP reader: 40-byte info header, 24 bpp, BI_RGB, bottom-up or top-down rows.
fn read_bmp(data: &[u8]) -> (usize, usize, Vec<[u8; 3]>) {
    assert_eq!(&data[0..2], b"BM");
    let u32_at = |i: usize| u32::from_le_bytes(data[i..i + 4].try_into().unwrap());
    let i32_at = |i: usize| i32::from_le_bytes(data[i..i + 4].try_into().unwrap());
    let offset = u32_at(10) as usize;
    assert_eq!(u32_at(14), 40, "BITMAPINFOHEADER");
    let w = i32_at(18) as usize;
    let h_raw = i32_at(22);
    assert_eq!(u16::from_le_bytes([data[28], data[29]]), 24, "24 bits per pixel");
    assert_eq!(u32_at(30), 0, "BI_RGB");
    let h = h_raw.unsigned_abs() as usize;
    let stride = (w * 3 + 3) & !3;
    let mut px = vec![[0u8; 3]; w * h];
    for y in 0..h {
        let row = if h_raw > 0 { h - 1 - y } else { y };
        for x in 0..w {
            let at = offset + row * stride + x * 3;
            px[y * w + x] = [data[at + 2], data[at + 1], data[at]];
        }
    }
    (w, h, px)
}

fn bmp_of(pict: &[u8]) -> (usize, usize, Vec<[u8; 3]>) {
    let p = to_picture(pict).expect("a raster picture");
    assert_eq!((p.ext, p.content_type), ("bmp", "image/bmp"));
    read_bmp(&p.data)
}

const RED: [u8; 3] = [255, 0, 0];
const GREEN: [u8; 3] = [0, 255, 0];
const BLUE: [u8; 3] = [0, 0, 255];
const WHITE: [u8; 3] = [255, 255, 255];
const BLACK: [u8; 3] = [0, 0, 0];
const ORANGE: [u8; 3] = [255, 128, 0];

#[test]
fn direct_bits_unpacked_32_bit() {
    let mut v = header(2, 2);
    direct_2x2(&mut v, 0, 0);
    let (w, h, px) = bmp_of(&end(v));
    assert_eq!((w, h), (2, 2));
    assert_eq!(px, vec![RED, GREEN, BLUE, WHITE]);
}

#[test]
fn bitmap_lands_on_its_dst_rect_over_white() {
    let mut v = header(4, 2);
    direct_2x2(&mut v, 0, 2);
    let (w, h, px) = bmp_of(&end(v));
    assert_eq!((w, h), (4, 2));
    assert_eq!(px, vec![WHITE, WHITE, RED, GREEN, WHITE, WHITE, BLUE, WHITE]);
}

/// Two-entry colour table: 0 = black, 1 = (FFFF, 8000, 0000) -> high bytes FF 80 00.
fn color_table(v: &mut Vec<u8>) {
    be32(v, 0);
    be16(v, 0);
    be16(v, 1);
    for (i, r, g, b) in [(0u16, 0u16, 0u16, 0u16), (1, 0xFFFF, 0x8000, 0x0000)] {
        be16(v, i);
        be16(v, r);
        be16(v, g);
        be16(v, b);
    }
}

#[test]
fn indexed_8_bit_rows_shorter_than_8_bytes_are_unpacked() {
    let mut v = header(4, 2);
    be16(&mut v, 0x0098);
    pixmap(&mut v, 4, 4, 2, 0, 0, 8, 1, 8);
    color_table(&mut v);
    src_dst(&mut v, 4, 2, 0, 0);
    v.extend_from_slice(&[0, 1, 0, 1, 1, 1, 0, 0]);
    let (w, h, px) = bmp_of(&end(v));
    assert_eq!((w, h), (4, 2));
    assert_eq!(px, vec![BLACK, ORANGE, BLACK, ORANGE, ORANGE, ORANGE, BLACK, BLACK]);
}

#[test]
fn indexed_8_bit_packbits_rows() {
    let mut v = header(10, 2);
    be16(&mut v, 0x0098);
    pixmap(&mut v, 10, 10, 2, 0, 0, 8, 1, 8);
    color_table(&mut v);
    src_dst(&mut v, 10, 2, 0, 0);
    // Row 0: byteCount 2, run of 10 x 1. Row 1: byteCount 11, literal 0,1,0,1,...
    v.extend_from_slice(&[2, 0xF7, 1]);
    v.extend_from_slice(&[11, 9, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1]);
    let (w, h, px) = bmp_of(&end(v));
    assert_eq!((w, h), (10, 2));
    assert!(px[..10].iter().all(|&p| p == ORANGE), "row 0: {:?}", &px[..10]);
    let row1: Vec<[u8; 3]> = (0..10).map(|x| if x % 2 == 0 { BLACK } else { ORANGE }).collect();
    assert_eq!(&px[10..], &row1[..]);
}

#[test]
fn direct_bits_packtype_4_component_planes() {
    let mut v = header(8, 1);
    be16(&mut v, 0x009A);
    be32(&mut v, 0x0000_00FF);
    pixmap(&mut v, 32, 8, 1, 4, 16, 32, 3, 8);
    src_dst(&mut v, 8, 1, 0, 0);
    let r: Vec<u8> = (0..8).map(|i| i * 30).collect();
    let b: Vec<u8> = (0..8).map(|i| 255 - i * 30).collect();
    let mut row = vec![7];
    row.extend_from_slice(&r);
    row.extend_from_slice(&[0xF9, 0x40]);
    row.push(7);
    row.extend_from_slice(&b);
    v.push(u8::try_from(row.len()).unwrap());
    v.extend_from_slice(&row);
    let (w, h, px) = bmp_of(&end(v));
    assert_eq!((w, h), (8, 1));
    let want: Vec<[u8; 3]> = (0..8).map(|i| [r[i], 0x40, b[i]]).collect();
    assert_eq!(px, want);
}

#[test]
fn one_bit_bitmap_is_black_on_white() {
    let mut v = header(10, 2);
    be16(&mut v, 0x0090);
    be16(&mut v, 2); // rowBytes without bit 15: a BitMap
    rect(&mut v, 0, 0, 2, 10);
    src_dst(&mut v, 10, 2, 0, 0);
    v.extend_from_slice(&[0b1010_0000, 0b0100_0000, 0xFF, 0xC0]);
    let (w, h, px) = bmp_of(&end(v));
    assert_eq!((w, h), (10, 2));
    let row0: Vec<[u8; 3]> = (0..10).map(|x| if [0, 2, 9].contains(&x) { BLACK } else { WHITE }).collect();
    assert_eq!(&px[..10], &row0[..]);
    assert!(px[10..].iter().all(|&p| p == BLACK));
}

#[test]
fn opcodes_before_the_bitmap_are_skipped() {
    let mut v = header(2, 2);
    be16(&mut v, 0x0001); // clip region: size 10 (incl. itself) + rect
    be16(&mut v, 10);
    rect(&mut v, 0, 0, 2, 2);
    be16(&mut v, 0x001A); // RGBFgCol
    v.extend_from_slice(&[0xFF; 6]);
    be16(&mut v, 0x00A1); // long comment, odd length, then a pad byte
    be16(&mut v, 100);
    be16(&mut v, 3);
    v.extend_from_slice(b"abc");
    v.push(0);
    be16(&mut v, 0x0007); // PnSize
    v.extend_from_slice(&[0, 1, 0, 1]);
    be16(&mut v, 0x0035); // reserved rect opcode: eight bytes, skipped
    rect(&mut v, 0, 0, 1, 1);
    direct_2x2(&mut v, 0, 0);
    let (_, _, px) = bmp_of(&end(v));
    assert_eq!(px, vec![RED, GREEN, BLUE, WHITE]);
}

fn fake_jpeg() -> Vec<u8> {
    let mut j = vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10];
    j.extend_from_slice(b"JFIF\0");
    j.extend((0..40u8).map(|i| i.wrapping_mul(7)));
    j.extend_from_slice(&[0xFF, 0xD9]);
    j
}

/// PowerPoint draws its blank picture box (an EMF), not the JPEG, for a QuickTime JPEG
/// (measured on a corpus deck's PDF; replaces an earlier unmeasured "JPEG as is" expectation).
#[test]
fn quicktime_jpeg_draws_the_blank_box() {
    let jpeg = fake_jpeg();
    let mut v = header(64, 48);
    be16(&mut v, 0x8200);
    let mut data = vec![0u8; 70];
    data.extend_from_slice(&jpeg);
    data.extend_from_slice(&[0; 6]);
    be32(&mut v, u32::try_from(data.len()).unwrap());
    v.extend_from_slice(&data);
    let p = to_picture(&end(v)).expect("the blank box");
    assert_eq!((p.ext, p.content_type), ("emf", "image/x-emf"));
    assert_ne!(p.data, jpeg);
}

#[test]
fn version_1_pictures_are_none() {
    // A vector-only version 2 picture is an EMF now: see tests_pict_vector.rs.
    let mut v1 = vec![];
    be16(&mut v1, 0);
    rect(&mut v1, 0, 0, 10, 10);
    v1.extend_from_slice(&[0x11, 0x01, 0xFF]);
    assert_eq!(to_picture(&v1), None);
    assert_eq!(to_picture(&[]), None);
}

#[test]
fn hostile_input_never_panics() {
    let mut v = header(2, 2);
    direct_2x2(&mut v, 0, 0);
    let good = end(v);
    for n in 0..good.len() {
        let _ = to_picture(&good[..n]);
    }
    let mut huge = header(30000, 30000);
    direct_2x2(&mut huge, 0, 0);
    assert_eq!(to_picture(&end(huge)), None, "a 30000 x 30000 frame is over the pixel cap");
    let mut seed = 0x1234_5678u32;
    for _ in 0..2000 {
        let mut bytes = header(16, 16);
        for _ in 0..200 {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
            bytes.push((seed >> 16) as u8);
        }
        let _ = to_picture(&bytes);
    }
}

/// The 0xF01C blip (instance 0x543, two UIDs): UIDs, 34-byte metafile header, then the PICT,
/// stored or deflated.
#[test]
fn pict_blips_decode_through_the_blip_store() {
    let mut v = header(2, 2);
    direct_2x2(&mut v, 0, 0);
    let pict = end(v);
    let deflated = miniz_oxide::deflate::compress_to_vec_zlib(&pict, 6);
    for (compression, body) in [(0xFEu8, pict.clone()), (0x00, deflated)] {
        let mut data = vec![0u8; 32];
        let mut mh = vec![0u8; 34];
        mh[0..4].copy_from_slice(&u32::try_from(pict.len()).unwrap().to_le_bytes());
        mh[28..32].copy_from_slice(&u32::try_from(body.len()).unwrap().to_le_bytes());
        mh[32] = compression;
        mh[33] = 0xFE;
        data.extend_from_slice(&mh);
        data.extend_from_slice(&body);
        let rec = Rec { ver: 0, instance: 0x543, kind: 0xF01C, data: &data, offset: 0 };
        let p = crate::blip::decode(&rec, usize::MAX).expect("PICT blip decodes");
        assert_eq!(p.ext, "bmp", "compression {compression:#x}");
        assert_eq!(read_bmp(&p.data).2, vec![RED, GREEN, BLUE, WHITE]);
    }
}

#[path = "tests_pict_vector.rs"]
#[allow(clippy::manual_is_multiple_of)]
mod vector;

#[path = "tests_pict_quicktime.rs"]
mod quicktime;

#[path = "tests_pict_instance.rs"]
mod instance;
