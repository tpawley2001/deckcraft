//! Webdings "n" (the filled circle) in metafile text, where Webdings is not installed: drawn as a
//! disc one em across, centred in its character cell and 0.30 em above the baseline, as PowerPoint
//! draws it (measured from PowerPoint's PDF of a WMF table preview: diameter 1.00 em, centre at
//! 0.51 of the dx advance and 0.30 em above the baseline).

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

/// CREATEFONTINDIRECT (em height, face, SYMBOL_CHARSET) and SELECTOBJECT, transparent background,
/// TA_BASELINE | TA_LEFT.
fn font_records(height: i32, face: &str) -> Vec<(u16, Vec<u8>)> {
    let mut f = i16s(&[height, 0, 0, 0, 400]);
    f.extend([0, 0, 0, 2, 0, 0, 0, 0]);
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
fn draw(face: &str, s: &str) -> image::RgbaImage {
    let mut recs = font_records(-720, face);
    recs.push(text_record(1440, 1080, s, &[740]));
    crate::metafile::rasterize(&wmf_with(2880, 1440, &recs), 288).expect("raster")
}

#[test]
fn webdings_circle_is_one_em_across() {
    let img = draw("Webdings", "n");
    let (x0, y0, x1, y1) = ink(&img).expect("ink");
    let (w, h) = (x1 - x0 + 1, y1 - y0 + 1);
    // 1.00 em = 72 px; allow 0.93..1.07 em.
    assert!((67..=77).contains(&w), "disc width {w} px, want ~72 ({x0}..{x1})");
    assert!((67..=77).contains(&h), "disc height {h} px, want ~72 ({y0}..{y1})");
    // Round and filled.
    let (cx, cy) = ((x0 + x1) / 2, (y0 + y1) / 2);
    assert!(img.get_pixel(cx, cy)[3] > 200, "filled in the middle");
    for (x, y) in [(x0, y0), (x1, y0), (x0, y1), (x1, y1)] {
        assert!(img.get_pixel(x, y)[3] < 128, "round, not a box: corner ({x}, {y})");
    }
}

#[test]
fn webdings_circle_is_centred_in_its_cell_above_the_baseline() {
    let img = draw("Webdings", "n");
    let (x0, y0, x1, y1) = ink(&img).expect("ink");
    let cx = f64::from(x0 + x1 + 1) / 2.0;
    let cy = f64::from(y0 + y1 + 1) / 2.0;
    // Cell 144..218 px: centre 181 px. Baseline 108 px; 0.30 em = 21.6 px above: 86.4 px.
    assert!((cx - 181.0).abs() <= 4.0, "centre x {cx}, want 181 (cell centre)");
    assert!((cy - 86.4).abs() <= 4.0, "centre y {cy}, want 86.4 (0.30 em above the baseline)");
}

#[test]
fn other_symbol_characters_are_not_discs() {
    // Webdings "g" (a filled square) keeps its look-alike glyph: square corners, not a disc.
    let img = draw("Webdings", "g");
    if let Some((x0, y0, x1, y1)) = ink(&img) {
        let (w, h) = (x1 - x0 + 1, y1 - y0 + 1);
        assert!(w < 67 || h < 67 || img.get_pixel(x0 + 1, y0 + 1)[3] > 128, "not turned into a one-em disc: {w}x{h}");
    }
}
