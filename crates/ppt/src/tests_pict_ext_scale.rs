//! An extended version 2 PICT header whose `srcRect` is larger than the raster limits: the canvas
//! is scaled down uniformly instead of the picture being dropped.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::to_picture;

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

#[test]
fn an_oversized_src_rect_is_scaled_down_not_dropped() {
    // Frame 100 x 1 pt; srcRect (0, 0, 1, 32000) is wider than the 16384-pixel side limit.
    let mut v = vec![];
    be16(&mut v, 0);
    rect(&mut v, 0, 0, 1, 100);
    be16(&mut v, 0x0011);
    be16(&mut v, 0x02FF);
    be16(&mut v, 0x0C00);
    be16(&mut v, 0xFFFE);
    be16(&mut v, 0);
    be32(&mut v, 23040 << 16);
    be32(&mut v, 72 << 16);
    rect(&mut v, 0, 0, 1, 32000);
    be32(&mut v, 0);
    // A 1x1 red DirectBitsRect (32-bit, unpacked) drawn at the right end of srcRect.
    be16(&mut v, 0x009A);
    be32(&mut v, 0x0000_00FF);
    be16(&mut v, 4 | 0x8000);
    rect(&mut v, 0, 0, 1, 1);
    be16(&mut v, 0); // pmVersion
    be16(&mut v, 1); // packType
    be32(&mut v, 0);
    be32(&mut v, 0x0048_0000);
    be32(&mut v, 0x0048_0000);
    be16(&mut v, 16);
    be16(&mut v, 32);
    be16(&mut v, 3);
    be16(&mut v, 8);
    v.extend_from_slice(&[0; 12]);
    rect(&mut v, 0, 0, 1, 1);
    rect(&mut v, 0, 31990, 1, 32000);
    be16(&mut v, 0);
    v.extend_from_slice(&[0, 255, 0, 0]);
    be16(&mut v, 0x00FF);
    let p = to_picture(&v).expect("a picture");
    assert_eq!(p.ext, "bmp");
    let d = &p.data;
    let w = i32::from_le_bytes(d[18..22].try_into().unwrap());
    let h = i32::from_le_bytes(d[22..26].try_into().unwrap());
    assert_eq!((w, h), (16384, 1));
    let px = |x: usize| [d[54 + x * 3 + 2], d[54 + x * 3 + 1], d[54 + x * 3]];
    assert_eq!(px(0), [255, 255, 255]);
    assert_eq!(px(16383), [255, 0, 0]);
    assert_eq!(px(16370), [255, 255, 255]);
}
