//! Wingdings "l" (0x6C, the round dot) in metafile text, where Wingdings is not installed: drawn as
//! a disc 0.574 em across whose centre is 0.372 em right of the pen position and 0.369 em above the
//! baseline, as PowerPoint draws it (measured from PowerPoint's PDF export of a WMF table: em
//! 3.344 pt, dot ink 1.92 pt across, 1.245 pt right of the glyph origin, 1.233 pt above the
//! baseline).

/// A placeable WMF (1440 units per inch, bounds `w` × `h`) holding `records` (function, parameter
/// bytes).
fn wmf_with(w: i16, h: i16, records: &[(u16, Vec<u8>)]) -> Vec<u8> {
    let mut body = Vec::new();
    for (func, params) in records {
        let mut p = params.clone();
        if p.len() % 2 == 1 {
            p.push(0);
        }
        body.extend(((6 + p.len()) as u32 / 2).to_le_bytes());
        body.extend(func.to_le_bytes());
        body.extend(p);
    }
    body.extend([3, 0, 0, 0, 0, 0]);
    let mut f = 0x9AC6_CDD7u32.to_le_bytes().to_vec();
    f.extend(0u16.to_le_bytes());
    for v in [0i16, 0, w, h] {
        f.extend(v.to_le_bytes());
    }
    f.extend(1440u16.to_le_bytes());
    f.extend(0u32.to_le_bytes());
    f.extend(0u16.to_le_bytes());
    let total = (f.len() + 18 + body.len()) / 2;
    for v in [1u16, 9, 0x300] {
        f.extend(v.to_le_bytes());
    }
    f.extend((total as u32).to_le_bytes());
    f.extend(16u16.to_le_bytes());
    f.extend(0u32.to_le_bytes());
    f.extend(0u16.to_le_bytes());
    f.extend(body);
    f
}

fn i16s(v: &[i32]) -> Vec<u8> {
    v.iter().flat_map(|x| (*x as i16).to_le_bytes()).collect()
}

/// CREATEFONTINDIRECT (em height, face, charset) and SELECTOBJECT, transparent background,
/// TA_BASELINE | TA_LEFT.
fn font_records(height: i32, face: &str, charset: u8) -> Vec<(u16, Vec<u8>)> {
    let mut f = i16s(&[height, 0, 0, 0, 400]);
    f.extend([0, 0, 0, charset, 0, 0, 0, 0]);
    f.extend(face.as_bytes());
    f.push(0);
    vec![(0x02FB, f), (0x012D, i16s(&[0])), (0x0102, i16s(&[1])), (0x012E, i16s(&[24]))]
}

/// EXTTEXTOUT at (x, y) with a dx array.
fn text_record(x: i32, y: i32, s: &str, dx: &[i32]) -> (u16, Vec<u8>) {
    let mut v = i16s(&[y, x, s.len() as i32, 0]);
    v.extend(s.as_bytes());
    if s.len() % 2 == 1 {
        v.push(0);
    }
    v.extend(i16s(dx));
    (0x0A32, v)
}

/// Bounding box (x0, y0, x1, y1) of the pixels at least half opaque and darker than mid-grey.
fn ink(img: &image::RgbaImage) -> Option<(u32, u32, u32, u32)> {
    let mut b: Option<(u32, u32, u32, u32)> = None;
    for (x, y, p) in img.enumerate_pixels() {
        if p[3] > 128 && (p[0] as u32 + p[1] as u32 + p[2] as u32) < 384 {
            b = Some(match b {
                None => (x, y, x, y),
                Some((a, c, d, e)) => (a.min(x), c.min(y), d.max(x), e.max(y)),
            });
        }
    }
    b
}

/// 2 × 1 inch (144 × 72 pt) drawn 288 px wide: 2 px per point. Em 720 units = 36 pt = 72 px;
/// reference point (1440, 1080) units = (144, 108) px on the baseline; dx 740 units = 74 px.
fn draw(face: &str, s: &str, charset: u8) -> image::RgbaImage {
    let mut recs = font_records(-720, face, charset);
    recs.push(text_record(1440, 1080, s, &[740]));
    crate::metafile::rasterize(&wmf_with(2880, 1440, &recs), 288).expect("raster")
}

/// The ink box is a filled round disc 38..=45 px across (0.574 em = 41.3 px).
fn assert_dot(img: &image::RgbaImage, what: &str) -> (f64, f64) {
    let (x0, y0, x1, y1) = ink(img).unwrap_or_else(|| panic!("{what}: no ink"));
    let (w, h) = (x1 - x0 + 1, y1 - y0 + 1);
    assert!((38..=45).contains(&w), "{what}: dot width {w} px, want ~41.3 (0.574 em) ({x0}..{x1})");
    assert!((38..=45).contains(&h), "{what}: dot height {h} px, want ~41.3 (0.574 em) ({y0}..{y1})");
    let (cx, cy) = ((x0 + x1) / 2, (y0 + y1) / 2);
    assert!(img.get_pixel(cx, cy)[3] > 200, "{what}: filled in the middle");
    for (x, y) in [(x0, y0), (x1, y0), (x0, y1), (x1, y1)] {
        assert!(img.get_pixel(x, y)[3] < 128, "{what}: round, not a box: corner ({x}, {y})");
    }
    (f64::from(x0 + x1 + 1) / 2.0, f64::from(y0 + y1 + 1) / 2.0)
}

#[test]
fn wingdings_dot_is_0_574_em_across() {
    assert_dot(&draw("Wingdings", "l", 2), "Wingdings l");
}

#[test]
fn wingdings_dot_sits_where_powerpoint_draws_it() {
    let (cx, cy) = assert_dot(&draw("Wingdings", "l", 2), "Wingdings l");
    // Pen at 144 px; 0.372 em = 26.8 px right: 170.8 px (the dx cell centre, 181 px, is wrong).
    assert!((cx - 170.8).abs() <= 3.0, "centre x {cx}, want 170.8 (0.372 em right of the pen)");
    // Baseline 108 px; 0.369 em = 26.6 px above: 81.4 px.
    assert!((cy - 81.4).abs() <= 3.0, "centre y {cy}, want 81.4 (0.369 em above the baseline)");
}

#[test]
fn wingdings_dot_keys_on_the_face_name_not_the_charset() {
    // An ANSI_CHARSET LOGFONT named Wingdings draws the same dot, as does the name in other case.
    assert_dot(&draw("Wingdings", "l", 0), "Wingdings l, ANSI_CHARSET");
    assert_dot(&draw("WINGDINGS", "l", 2), "WINGDINGS l");
}

#[test]
fn other_wingdings_codes_and_wingdings_2_are_not_discs() {
    // Wingdings "n" (a filled square) keeps its look-alike glyph: square corners, not a disc.
    for (face, s) in [("Wingdings", "n"), ("Wingdings 2", "l"), ("Wingdings 3", "l")] {
        let img = draw(face, s, 2);
        if let Some((x0, y0, x1, y1)) = ink(&img) {
            let (w, h) = (x1 - x0 + 1, y1 - y0 + 1);
            let disc = (38..=45).contains(&w) && (38..=45).contains(&h) && img.get_pixel(x0, y0)[3] < 128 && img.get_pixel(x1, y1)[3] < 128;
            assert!(!disc, "{face} {s:?}: not turned into the 0.574-em Wingdings dot ({w}x{h})");
        }
    }
}
