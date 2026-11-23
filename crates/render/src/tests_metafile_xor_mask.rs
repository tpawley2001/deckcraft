//! A WMF that draws a shape with the XOR / black mask / XOR idiom rasterises as the XOR shape
//! clipped to the mask: no black, and nothing outside the mask.

fn h16(v: i32) -> Vec<u8> {
    (v as i16).to_le_bytes().to_vec()
}

fn wrec(func: u16, params: &[Vec<u8>]) -> Vec<u8> {
    let p = params.concat();
    let mut v = (((6 + p.len()) / 2) as u32).to_le_bytes().to_vec();
    v.extend(func.to_le_bytes());
    v.extend(p);
    v
}

fn plain_wmf(records: &[Vec<u8>]) -> Vec<u8> {
    let body: Vec<u8> = records.concat();
    let eof = wrec(0, &[]);
    let total = (18 + body.len() + eof.len()) / 2;
    let mut f = Vec::new();
    for w in [1u16, 9, 0x300] {
        f.extend(w.to_le_bytes());
    }
    f.extend((total as u32).to_le_bytes());
    f.extend(16u16.to_le_bytes());
    f.extend(0u32.to_le_bytes());
    f.extend(0u16.to_le_bytes());
    f.extend(body);
    f.extend(eof);
    f
}

/// A box filled with a fresh solid brush `colorref` (object slot 1; slot 0 holds the null pen).
fn filled(colorref: u32, l: i32, t: i32, r: i32, b: i32) -> Vec<Vec<u8>> {
    vec![
        wrec(0x02FC, &[h16(0), colorref.to_le_bytes().to_vec(), h16(0)]),
        wrec(0x012D, &[h16(1)]),
        wrec(0x0324, &[h16(4), h16(l), h16(t), h16(r), h16(t), h16(r), h16(b), h16(l), h16(b)]),
        wrec(0x01F0, &[h16(1)]),
    ]
}

#[test]
fn xor_black_mask_xor_rasterises_the_xor_shape_inside_the_mask() {
    let rop2 = |m: i32| wrec(0x0104, &[h16(m), h16(0)]);
    let mut recs = vec![
        wrec(0x020C, &[h16(100), h16(100)]),
        wrec(0x02FA, &[h16(5), h16(0), h16(0), 0u32.to_le_bytes().to_vec()]),
        wrec(0x012D, &[h16(0)]),
        rop2(7),
    ];
    recs.extend(filled(0x0000FF, 0, 0, 100, 100));
    recs.push(rop2(13));
    recs.extend(filled(0, 25, 25, 75, 75));
    recs.push(rop2(7));
    recs.extend(filled(0x0000FF, 0, 0, 100, 100));
    let img = crate::metafile::rasterize(&plain_wmf(&recs), 100).expect("rasterises");
    let red = |p: &image::Rgba<u8>| p[0] > 200 && p[1] < 50 && p[2] < 50 && p[3] > 200;
    let inside = img.get_pixel(50, 50);
    assert!(red(inside), "inside the mask: {inside:?}");
    let outside = img.get_pixel(10, 10);
    assert!(!red(outside), "outside the mask: {outside:?}");
    assert_eq!(outside[3], 0, "outside the mask is background, not black: {outside:?}");
}
