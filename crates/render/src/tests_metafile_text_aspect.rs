//! Metafile text under a non-uniform mapping keeps the font's own aspect (GDI compatible mode):
//! "AB" in Arial drawn through a 1000 × 1000 window onto a 200 × 100 viewport has glyphs as wide
//! as the same text under a uniform map with the same device height and positions.

/// A plain WMF: MM_ANISOTROPIC, window 1000 × 1000 onto a `vw` × `vh` viewport, Arial with em
/// height 100 logical units, TA_TOP | TA_LEFT, transparent, then "AB" at (100, 100) with `dx`.
fn wmf(vw: i32, vh: i32, dx: i32) -> Vec<u8> {
    let i16s = |v: &[i32]| v.iter().flat_map(|x| (*x as i16).to_le_bytes()).collect::<Vec<u8>>();
    let mut font = i16s(&[-100, 0, 0, 0, 400]);
    font.extend([0, 0, 0, 0, 0, 0, 0, 0]);
    font.extend(b"Arial\0");
    let mut text = i16s(&[100, 100, 2, 0]);
    text.extend(b"AB");
    text.extend(i16s(&[dx, dx]));
    let records: Vec<(u16, Vec<u8>)> = vec![
        (0x0103, i16s(&[8])),
        (0x020C, i16s(&[1000, 1000])),
        (0x020E, i16s(&[vh, vw])),
        (0x02FB, font),
        (0x012D, i16s(&[0])),
        (0x0102, i16s(&[1])),
        (0x0A32, text),
    ];
    let mut body = Vec::new();
    for (func, p) in &records {
        body.extend(((6 + p.len()) as u32 / 2).to_le_bytes());
        body.extend(func.to_le_bytes());
        body.extend(p);
    }
    body.extend([3, 0, 0, 0, 0, 0]);
    let mut f = Vec::new();
    for v in [1u16, 9, 0x300] {
        f.extend(v.to_le_bytes());
    }
    f.extend((((18 + body.len()) / 2) as u32).to_le_bytes());
    f.extend(16u16.to_le_bytes());
    f.extend(0u32.to_le_bytes());
    f.extend(0u16.to_le_bytes());
    f.extend(body);
    f
}

/// Width in pixels of the pixels at least half opaque and darker than mid-grey.
fn ink_width(img: &image::RgbaImage) -> u32 {
    let xs: Vec<u32> =
        img.enumerate_pixels().filter(|(_, _, p)| p[3] > 128 && (p[0] as u32 + p[1] as u32 + p[2] as u32) < 384).map(|(x, _, _)| x).collect();
    match (xs.iter().min(), xs.iter().max()) {
        (Some(a), Some(b)) => b - a + 1,
        _ => 0,
    }
}

#[test]
fn anisotropic_text_keeps_the_fonts_widths() {
    // Both at 4 px per device unit: em 10 units = 40 px; characters 12 units = 48 px apart.
    let stretched = crate::metafile::rasterize(&wmf(200, 100, 60), 800).expect("raster");
    let uniform = crate::metafile::rasterize(&wmf(100, 100, 120), 400).expect("raster");
    let (a, b) = (f64::from(ink_width(&stretched)), f64::from(ink_width(&uniform)));
    assert!(b > 40.0, "uniform ink {b} px");
    assert!((a - b).abs() <= b * 0.1, "ink width {a} px under the anisotropic map, {b} px under the uniform one");
}
