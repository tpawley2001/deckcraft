//! MERGEPAINT (raster operation 0x00BB0226: destination = NOT source OR destination) in bitmap
//! records. Old Office clip art draws a transparent picture as a MERGEPAINT of a black-on-white mask
//! (which whitens where the mask is black and leaves the destination where it is white), then a
//! SRCAND of the colour picture. The mask must never appear as a black box.

fn h16(v: i32) -> Vec<u8> {
    (v as i16).to_le_bytes().to_vec()
}

fn wrec(func: u16, params: &[Vec<u8>]) -> Vec<u8> {
    let mut p = params.concat();
    if !p.len().is_multiple_of(2) {
        p.push(0);
    }
    let mut v = (((6 + p.len()) / 2) as u32).to_le_bytes().to_vec();
    v.extend(func.to_le_bytes());
    v.extend(p);
    v
}

fn plain_wmf(records: &[Vec<u8>]) -> Vec<u8> {
    let body: Vec<u8> = records.concat();
    let eof = wrec(0, &[]);
    let total = (18 + body.len() + eof.len()) / 2;
    let max = records.iter().map(|r| r.len() / 2).max().unwrap_or(3) as u32;
    let mut f = Vec::new();
    for w in [1u16, 9, 0x300] {
        f.extend(w.to_le_bytes());
    }
    f.extend((total as u32).to_le_bytes());
    f.extend(16u16.to_le_bytes());
    f.extend(max.to_le_bytes());
    f.extend(0u16.to_le_bytes());
    f.extend(body);
    f.extend(eof);
    f
}

const MERGEPAINT: u32 = 0x00BB_0226;
const SRCAND: u32 = 0x0088_00C6;
const SRCPAINT: u32 = 0x00EE_0086;

/// An 8 x 1 24-bit bottom-up DIB: four `left` pixels then four `right` ones, each an RGB triple.
/// (Wide enough that smoothing while stretching never reaches the sampled points.)
fn dib_2x1(left: [u8; 3], right: [u8; 3]) -> Vec<u8> {
    let mut d = Vec::new();
    d.extend(40u32.to_le_bytes());
    d.extend(8i32.to_le_bytes());
    d.extend(1i32.to_le_bytes());
    d.extend(1u16.to_le_bytes());
    d.extend(24u16.to_le_bytes());
    d.extend([0u8; 24]);
    for c in [left, left, left, left, right, right, right, right] {
        d.extend([c[2], c[1], c[0]]);
    }
    d
}

/// META_STRETCHDIB of `dib` (8 x 1 source) over the whole 100 x 100 window with raster operation `rop`.
fn stretch_dib(rop: u32, dib: Vec<u8>) -> Vec<u8> {
    wrec(0x0F43, &[rop.to_le_bytes().to_vec(), h16(0), h16(1), h16(8), h16(0), h16(0), h16(100), h16(100), h16(0), h16(0), dib])
}

/// A red box over the whole window (null pen, solid brush), as a destination to draw on.
fn red_backdrop() -> Vec<Vec<u8>> {
    vec![
        wrec(0x02FA, &[h16(5), h16(0), h16(0), 0u32.to_le_bytes().to_vec()]),
        wrec(0x012D, &[h16(0)]),
        wrec(0x02FC, &[h16(0), 0x0000_00FFu32.to_le_bytes().to_vec(), h16(0)]),
        wrec(0x012D, &[h16(1)]),
        wrec(0x0324, &[h16(4), h16(0), h16(0), h16(100), h16(0), h16(100), h16(100), h16(0), h16(100)]),
        wrec(0x01F0, &[h16(1)]),
    ]
}

fn picture(backdrop: bool, blits: Vec<Vec<u8>>) -> Vec<u8> {
    let mut recs = vec![wrec(0x020C, &[h16(100), h16(100)])];
    if backdrop {
        recs.extend(red_backdrop());
    }
    recs.extend(blits);
    plain_wmf(&recs)
}

const BLACK: [u8; 3] = [0, 0, 0];
const WHITE: [u8; 3] = [255, 255, 255];
const BLUE: [u8; 3] = [0, 0, 255];

fn px(bytes: &[u8], x: u32) -> image::Rgba<u8> {
    let img = crate::metafile::rasterize(bytes, 100).expect("rasterises");
    *img.get_pixel(x, 50)
}

fn is(p: image::Rgba<u8>, rgb: [u8; 3]) -> bool {
    p[3] > 200 && (0..3).all(|i| p[i].abs_diff(rgb[i]) < 40)
}

#[test]
fn mergepaint_mask_whitens_where_black_and_keeps_the_destination_where_white() {
    let wmf = picture(true, vec![stretch_dib(MERGEPAINT, dib_2x1(BLACK, WHITE))]);
    let (l, r) = (px(&wmf, 15), px(&wmf, 85));
    assert!(is(l, WHITE), "NOT black OR red = white, got {l:?}");
    assert!(is(r, [255, 0, 0]), "NOT white OR red = red (destination kept), got {r:?}");
}

#[test]
fn mergepaint_mask_on_an_empty_picture_draws_only_its_black_part_as_white() {
    let wmf = picture(false, vec![stretch_dib(MERGEPAINT, dib_2x1(BLACK, WHITE))]);
    let (l, r) = (px(&wmf, 15), px(&wmf, 85));
    assert!(is(l, WHITE), "black mask pixel draws white, got {l:?}");
    assert_eq!(r[3], 0, "white mask pixel leaves the picture empty, got {r:?}");
}

#[test]
fn mergepaint_then_srcand_draws_the_picture_and_keeps_white_inside_the_mask() {
    // Mask: opaque (black) everywhere. Picture: blue on the left, white on the right (white text on
    // a coloured band in real files). Over red: blue, and white (not red, not black) on the right.
    let wmf = picture(true, vec![stretch_dib(MERGEPAINT, dib_2x1(BLACK, BLACK)), stretch_dib(SRCAND, dib_2x1(BLUE, WHITE))]);
    let (l, r) = (px(&wmf, 15), px(&wmf, 85));
    assert!(is(l, BLUE), "blue AND white = blue, got {l:?}");
    assert!(is(r, WHITE), "white AND white = white (the mask whitened it), got {r:?}");
}

#[test]
fn mergepaint_then_srcand_leaves_the_destination_outside_the_mask() {
    let wmf = picture(true, vec![stretch_dib(MERGEPAINT, dib_2x1(BLACK, WHITE)), stretch_dib(SRCAND, dib_2x1(BLUE, WHITE))]);
    let (l, r) = (px(&wmf, 15), px(&wmf, 85));
    assert!(is(l, BLUE), "inside the mask the picture shows, got {l:?}");
    assert!(is(r, [255, 0, 0]), "outside the mask the red destination shows, got {r:?}");
}

#[test]
fn srcpaint_is_unchanged() {
    let wmf = picture(false, vec![stretch_dib(SRCPAINT, dib_2x1(BLACK, BLUE))]);
    let (l, r) = (px(&wmf, 15), px(&wmf, 85));
    assert_eq!(l[3], 0, "SRCPAINT leaves black source pixels out, got {l:?}");
    assert!(is(r, BLUE), "SRCPAINT draws the other pixels, got {r:?}");
}
