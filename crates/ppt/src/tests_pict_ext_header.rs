//! Extended version 2 PICT header (`0x0C00`, version -2): the opcodes are in the `srcRect`
//! coordinate space at hRes x vRes, and drawing maps `srcRect` onto `picFrame`
//! ("Inside Macintosh: Imaging With QuickDraw", Appendix A). PowerPoint draws the whole image.

use super::{BLUE, GREEN, RED, WHITE, be16, be32, bmp_of, direct_2x2, end, rect};

/// picSize, picFrame (72 dpi), version 2, then an extended header: version -2, hRes = vRes = `dpi`,
/// `srcRect` = (top, left, bottom, right).
fn ext_header(frame_w: i16, frame_h: i16, dpi: u16, src: (i16, i16, i16, i16)) -> Vec<u8> {
    let mut v = vec![];
    be16(&mut v, 0);
    rect(&mut v, 0, 0, frame_h, frame_w);
    be16(&mut v, 0x0011);
    be16(&mut v, 0x02FF);
    be16(&mut v, 0x0C00);
    be16(&mut v, 0xFFFE); // version -2
    be16(&mut v, 0);
    be32(&mut v, u32::from(dpi) << 16);
    be32(&mut v, u32::from(dpi) << 16);
    rect(&mut v, src.0, src.1, src.2, src.3);
    be32(&mut v, 0);
    v
}

#[test]
fn a_high_resolution_picture_keeps_all_of_its_bitmap() {
    // Frame 2 x 1 pt; at 144 dpi the picture is 4 x 2 pixels: srcRect (0, 0, 2, 4).
    let mut v = ext_header(2, 1, 144, (0, 0, 2, 4));
    direct_2x2(&mut v, 0, 2);
    let (w, h, px) = bmp_of(&end(v));
    assert_eq!((w, h), (4, 2));
    assert_eq!(px, vec![WHITE, WHITE, RED, GREEN, WHITE, WHITE, BLUE, WHITE]);
}

#[test]
fn a_src_rect_away_from_the_origin_is_the_picture_space() {
    // srcRect (100, 200, 102, 204): a bitmap at top 100, left 202 is the right half of the picture.
    let mut v = ext_header(2, 1, 144, (100, 200, 102, 204));
    direct_2x2(&mut v, 100, 202);
    let (w, h, px) = bmp_of(&end(v));
    assert_eq!((w, h), (4, 2));
    assert_eq!(px, vec![WHITE, WHITE, RED, GREEN, WHITE, WHITE, BLUE, WHITE]);
}

#[test]
fn a_72_dpi_extended_header_is_unchanged() {
    // srcRect == picFrame: as before.
    let mut v = ext_header(4, 2, 72, (0, 0, 2, 4));
    direct_2x2(&mut v, 0, 2);
    let (w, h, px) = bmp_of(&end(v));
    assert_eq!((w, h), (4, 2));
    assert_eq!(px, vec![WHITE, WHITE, RED, GREEN, WHITE, WHITE, BLUE, WHITE]);
}

#[test]
fn a_version_minus_one_header_keeps_the_frame() {
    // Version -1 carries a fixed-point bounding box, not a srcRect: the frame stays the space.
    let mut v = vec![];
    be16(&mut v, 0);
    rect(&mut v, 0, 0, 2, 4);
    be16(&mut v, 0x0011);
    be16(&mut v, 0x02FF);
    be16(&mut v, 0x0C00);
    be16(&mut v, 0xFFFF);
    be16(&mut v, 0xFFFF);
    for x in [0u32, 0, 4 << 16, 2 << 16, 0] {
        be32(&mut v, x);
    }
    direct_2x2(&mut v, 0, 2);
    let (w, h, px) = bmp_of(&end(v));
    assert_eq!((w, h), (4, 2));
    assert_eq!(px, vec![WHITE, WHITE, RED, GREEN, WHITE, WHITE, BLUE, WHITE]);
}
