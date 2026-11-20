//! A LOGFONT width in metafile text is measured against the legacy (OS/2 version 0-2) average
//! character width: the weighted average of 'a'..'z' and the space from the OpenType spec. A font
//! whose lfWidth equals that average draws at its natural width, even when the requested face
//! (Arial, Times New Roman, Courier New) is drawn with a metric-compatible substitute whose own
//! OS/2 `xAvgCharWidth` follows the newer all-glyphs rule.

/// A plain WMF: MM_ANISOTROPIC, window 1000 × 1000 onto a 100 × 100 viewport (uniform), a font
/// of em height 100 logical units with the given width, weight and face, TA_TOP | TA_LEFT,
/// transparent, then TEXTOUT "nnnnnnnn" at (50, 300) with no dx array.
fn wmf(face: &str, width: i32, weight: i32) -> Vec<u8> {
    let i16s = |v: &[i32]| v.iter().flat_map(|x| (*x as i16).to_le_bytes()).collect::<Vec<u8>>();
    let mut font = i16s(&[-100, width, 0, 0, weight]);
    font.extend([0, 0, 0, 0, 0, 0, 0, 0]);
    font.extend(face.as_bytes());
    font.push(0);
    if font.len() % 2 == 1 {
        font.push(0);
    }
    let s = b"nnnnnnnn";
    let mut text = i16s(&[s.len() as i32]);
    text.extend(s);
    text.extend(i16s(&[300, 50]));
    let records: Vec<(u16, Vec<u8>)> = vec![
        (0x0103, i16s(&[8])),
        (0x020C, i16s(&[1000, 1000])),
        (0x020E, i16s(&[100, 100])),
        (0x02FB, font),
        (0x012D, i16s(&[0])),
        (0x0102, i16s(&[1])),
        (0x0521, text),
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

/// Ink width of "nnnnnnnn" with `width` divided by the same text at lfWidth 0 (natural).
fn ratio(face: &str, width: i32, weight: i32) -> f64 {
    let natural = crate::metafile::rasterize(&wmf(face, 0, weight), 800).expect("raster");
    let sized = crate::metafile::rasterize(&wmf(face, width, weight), 800).expect("raster");
    let n = f64::from(ink_width(&natural));
    assert!(n > 100.0, "{face}: natural ink {n} px");
    f64::from(ink_width(&sized)) / n
}

// Expected lfWidth = round(legacy weighted average / 2048 × 100), computed from the substitutes'
// advances: Arial 904.5 -> 44, Arial Bold 980.2 -> 48, Times New Roman 821.8 -> 40,
// Courier New 1229 -> 60 (its OS/2 value is the same).

#[test]
fn arial_width_at_its_legacy_average_draws_at_natural_width() {
    let r = ratio("Arial", 44, 400);
    assert!((r - 1.0).abs() <= 0.04, "Arial lfWidth 44 / natural = {r}");
}

#[test]
fn arial_bold_width_at_its_legacy_average_draws_at_natural_width() {
    let r = ratio("Arial", 48, 700);
    assert!((r - 1.0).abs() <= 0.04, "Arial Bold lfWidth 48 / natural = {r}");
}

#[test]
fn times_width_at_its_legacy_average_draws_at_natural_width() {
    let r = ratio("Times New Roman", 40, 400);
    assert!((r - 1.0).abs() <= 0.04, "Times New Roman lfWidth 40 / natural = {r}");
}

#[test]
fn half_the_legacy_average_draws_at_half_width() {
    let r = ratio("Arial", 22, 400);
    assert!((r - 0.5).abs() <= 0.05, "Arial lfWidth 22 / natural = {r}");
}

#[test]
fn courier_new_is_unchanged() {
    let r = ratio("Courier New", 60, 400);
    assert!((r - 1.0).abs() <= 0.04, "Courier New lfWidth 60 / natural = {r}");
}
