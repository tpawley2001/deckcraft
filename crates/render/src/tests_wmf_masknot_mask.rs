//! The XOR / mask / XOR idiom ([MS-WMF] 2.1.1.7) with a mask whose net result is black drawn another way:
//! R2_MASKNOTPEN (D and not P) with an all-white brush (solid or an 8 x 8 DIB pattern), or R2_BLACK. The
//! picture is the XORed shape clipped to the mask, as with a solid black R2_COPYPEN mask.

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

fn rop2(m: i32) -> Vec<u8> {
    wrec(0x0104, &[h16(m), h16(0)])
}

fn boxpoly(l: i32, t: i32, r: i32, b: i32) -> Vec<u8> {
    wrec(0x0324, &[h16(4), h16(l), h16(t), h16(r), h16(t), h16(r), h16(b), h16(l), h16(b)])
}

/// A solid brush `colorref` in slot 1, a box, then the brush deleted (slot 0 holds the null pen).
fn filled(colorref: u32, l: i32, t: i32, r: i32, b: i32) -> Vec<Vec<u8>> {
    vec![wrec(0x02FC, &[h16(0), colorref.to_le_bytes().to_vec(), h16(0)]), wrec(0x012D, &[h16(1)]), boxpoly(l, t, r, b), wrec(0x01F0, &[h16(1)])]
}

/// META_DIBCREATEPATTERNBRUSH (BS_DIBPATTERNPT, DIB_RGB_COLORS): an 8 x 8 24-bit DIB, every pixel white.
fn white_dib_pattern_brush() -> Vec<u8> {
    let mut dib = Vec::new();
    dib.extend(40u32.to_le_bytes());
    dib.extend(8i32.to_le_bytes());
    dib.extend(8i32.to_le_bytes());
    dib.extend(1u16.to_le_bytes());
    dib.extend(24u16.to_le_bytes());
    dib.extend([0u8; 24]);
    dib.extend([0xFFu8; 8 * 24]);
    wrec(0x0142, &[h16(5), h16(0), dib])
}

/// XOR a red box over the window, the mask records (25..75), the same red box XORed again.
fn picture(mask: Vec<Vec<u8>>) -> Vec<u8> {
    let mut recs = vec![
        wrec(0x020C, &[h16(100), h16(100)]),
        wrec(0x02FA, &[h16(5), h16(0), h16(0), 0u32.to_le_bytes().to_vec()]),
        wrec(0x012D, &[h16(0)]),
        rop2(7),
    ];
    recs.extend(filled(0x0000FF, 0, 0, 100, 100));
    recs.extend(mask);
    recs.push(rop2(7));
    recs.extend(filled(0x0000FF, 0, 0, 100, 100));
    recs.push(rop2(13));
    plain_wmf(&recs)
}

fn red(p: &image::Rgba<u8>) -> bool {
    p[0] > 200 && p[1] < 50 && p[2] < 50 && p[3] > 200
}

fn assert_masked_red(bytes: &[u8], what: &str) {
    let img = crate::metafile::rasterize(bytes, 100).expect("rasterises");
    for (x, y) in [(50, 50), (30, 30), (70, 70)] {
        let p = img.get_pixel(x, y);
        assert!(red(p), "{what}: inside the mask at {x},{y} is red, got {p:?}");
    }
    for (x, y) in [(10, 10), (90, 50), (50, 90)] {
        let p = img.get_pixel(x, y);
        assert_eq!(p[3], 0, "{what}: outside the mask at {x},{y} is empty, got {p:?}");
    }
}

#[test]
fn masknotpen_white_solid_mask_clips_the_xor_shape() {
    let mut mask = vec![rop2(3)];
    mask.extend(filled(0x00FF_FFFF, 25, 25, 75, 75));
    assert_masked_red(&picture(mask), "MASKNOTPEN white solid");
}

#[test]
fn masknotpen_white_dib_pattern_mask_clips_the_xor_shape() {
    let mask = vec![rop2(3), white_dib_pattern_brush(), wrec(0x012D, &[h16(1)]), boxpoly(25, 25, 75, 75), wrec(0x01F0, &[h16(1)])];
    assert_masked_red(&picture(mask), "MASKNOTPEN white DIB pattern");
}

#[test]
fn black_rop_mask_clips_the_xor_shape() {
    let mut mask = vec![rop2(1)];
    mask.extend(filled(0x0000_FF00, 25, 25, 75, 75));
    assert_masked_red(&picture(mask), "R2_BLACK");
}

#[test]
fn masknotpen_grey_mask_is_not_the_idiom() {
    // D and not grey is not black: not the idiom, so the inside is not the plain red XOR shape.
    let mut mask = vec![rop2(3)];
    mask.extend(filled(0x0080_8080, 25, 25, 75, 75));
    let img = crate::metafile::rasterize(&picture(mask), 100).expect("rasterises");
    let p = img.get_pixel(50, 50);
    assert!(!red(p), "MASKNOTPEN grey: not drawn as the XOR shape, got {p:?}");
}
