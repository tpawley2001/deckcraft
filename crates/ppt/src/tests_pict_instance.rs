//! PICT blips with one UID (recInstance 0x542, [MS-ODRAW] 2.2.29) draw PowerPoint's blank picture
//! box (white fill, black hairline) over the picture's area whatever they hold; PICT blips with two
//! UIDs (0x543) are drawn. Measured from PowerPoint's PDF export of real .ppt files: every 0x542
//! PICT seen (vector charts, single bitmaps, small text pictures, version 1) is a blank box, every
//! 0x543 PICT seen is drawn. Registered from tests_pict.rs.

use super::{be16, direct_2x2, end, header, read_bmp, rect};
use crate::pict::Rect;
use crate::record::Rec;

const RED: [u8; 3] = [255, 0, 0];
const GREEN: [u8; 3] = [0, 255, 0];
const BLUE: [u8; 3] = [0, 0, 255];
const WHITE: [u8; 3] = [255, 255, 255];

/// A 0xF01C blip record's data: `uids` UID bytes, the 34-byte metafile header, then `pict` stored
/// (compression 0xFE) or deflated (0x00).
fn blip_data(uids: usize, pict: &[u8], deflate: bool) -> Vec<u8> {
    let body = if deflate { miniz_oxide::deflate::compress_to_vec_zlib(pict, 6) } else { pict.to_vec() };
    let mut data = vec![0u8; uids];
    let mut mh = vec![0u8; 34];
    mh[0..4].copy_from_slice(&u32::try_from(pict.len()).unwrap().to_le_bytes());
    mh[28..32].copy_from_slice(&u32::try_from(body.len()).unwrap().to_le_bytes());
    mh[32] = if deflate { 0x00 } else { 0xFE };
    mh[33] = 0xFE;
    data.extend_from_slice(&mh);
    data.extend_from_slice(&body);
    data
}

fn decode(instance: u16, data: &[u8]) -> crate::blip::Picture {
    let rec = Rec { ver: 0, instance, kind: 0xF01C, data, offset: 0 };
    crate::blip::decode(&rec, usize::MAX).expect("the PICT blip decodes to a picture")
}

fn blank(top: i16, left: i16, bottom: i16, right: i16) -> Vec<u8> {
    crate::pict_emf::blank_box(Rect { top, left, bottom, right }).expect("a blank box").data
}

/// A version 2 PICT 30 wide, 20 tall holding a 2x2 bitmap.
fn bitmap_pict() -> Vec<u8> {
    let mut v = header(30, 20);
    direct_2x2(&mut v, 0, 0);
    end(v)
}

#[test]
fn one_uid_bitmap_pict_draws_the_blank_box() {
    for deflate in [false, true] {
        let p = decode(0x542, &blip_data(16, &bitmap_pict(), deflate));
        assert_eq!((p.ext, p.content_type), ("emf", "image/x-emf"), "deflate {deflate}");
        assert!(p.data == blank(0, 0, 20, 30), "blank box of the 30x20 frame, deflate {deflate}");
    }
}

#[test]
fn two_uid_bitmap_pict_still_draws_its_pixels() {
    // A 2x2 bitmap PICT with two UIDs: drawn, pixel for pixel.
    let mut v = header(2, 2);
    direct_2x2(&mut v, 0, 0);
    let p = decode(0x543, &blip_data(32, &end(v), false));
    assert_eq!(p.ext, "bmp");
    assert_eq!(read_bmp(&p.data).2, vec![RED, GREEN, BLUE, WHITE]);
}

#[test]
fn one_uid_version_1_pict_draws_the_blank_box_of_its_frame() {
    // picSize, picFrame (10, 20, 50, 100), version 1 opcode 0x1101, a clipRgn, then EndOfPicture.
    let mut v = vec![];
    be16(&mut v, 0);
    rect(&mut v, 10, 20, 50, 100);
    be16(&mut v, 0x1101);
    v.push(0x01);
    be16(&mut v, 10);
    rect(&mut v, 10, 20, 50, 100);
    v.push(0xFF);
    let p = decode(0x542, &blip_data(16, &v, false));
    assert_eq!(p.ext, "emf");
    assert!(p.data == blank(10, 20, 50, 100), "blank box of the 80x40 frame");
}

#[test]
fn one_uid_extended_header_pict_uses_the_src_rect_space() {
    // Extended version 2 header (0x0C00, version -2): opcodes are in srcRect (0, 0, 200, 300).
    let mut v = vec![];
    be16(&mut v, 0);
    rect(&mut v, 0, 0, 20, 30);
    be16(&mut v, 0x0011);
    be16(&mut v, 0x02FF);
    be16(&mut v, 0x0C00);
    be16(&mut v, 0xFFFE);
    be16(&mut v, 0);
    v.extend_from_slice(&0x0048_0000u32.to_be_bytes());
    v.extend_from_slice(&0x0048_0000u32.to_be_bytes());
    rect(&mut v, 0, 0, 200, 300);
    v.extend_from_slice(&[0; 4]);
    direct_2x2(&mut v, 0, 0);
    let p = decode(0x542, &blip_data(16, &end(v), false));
    assert_eq!(p.ext, "emf");
    assert!(p.data == blank(0, 0, 200, 300), "blank box of the srcRect space");
}
