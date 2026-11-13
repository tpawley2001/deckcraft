//! MT Extra in metafile text (Equation Editor previews), where MT Extra is not installed: an
//! embellishment set with its own TextOut at the base letter's x (code 0x72, the vector arrow) is
//! drawn above the letter's x-height, not at the baseline and not as a missing-glyph box; brace
//! pieces draw as a horizontal brace.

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

/// CREATEFONTINDIRECT (em height, face, charset) then SELECTOBJECT of object `slot`.
fn font(height: i32, face: &str, charset: u8, slot: i32) -> Vec<(u16, Vec<u8>)> {
    let mut f = i16s(&[height, 0, 0, 0, 400]);
    f.extend([0, 0, 0, charset, 0, 0, 0, 0]);
    f.extend(face.as_bytes());
    f.push(0);
    vec![(0x02FB, f), (0x012D, i16s(&[slot]))]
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

fn inked(p: &image::Rgba<u8>) -> bool {
    p[3] > 128 && (p[0] as u32 + p[1] as u32 + p[2] as u32) < 384
}

/// Bounding box (x0, y0, x1, y1) of the inked pixels `keep` accepts.
fn ink(img: &image::RgbaImage, keep: impl Fn(u32, u32) -> bool) -> Option<(u32, u32, u32, u32)> {
    let mut b: Option<(u32, u32, u32, u32)> = None;
    for (x, y, p) in img.enumerate_pixels() {
        if inked(p) && keep(x, y) {
            b = Some(match b {
                None => (x, y, x, y),
                Some((a, c, d, e)) => (a.min(x), c.min(y), d.max(x), e.max(y)),
            });
        }
    }
    b
}

/// 1 × 0.5 inch drawn 960 px wide (1.5 units per px). 12 pt = 240 units = 160 px em; "u" at
/// (480, 480) units = (320, 320) px on the baseline, then `mark` in MT Extra at the same point.
fn draw(mark: Option<&str>) -> image::RgbaImage {
    let mut recs = font(-240, "Times New Roman", 0, 0);
    recs.push((0x0102, i16s(&[1])));
    recs.push((0x012E, i16s(&[24])));
    recs.push(text_record(480, 480, "u", &[120]));
    if let Some(m) = mark {
        recs.extend(font(-240, "MT Extra", 2, 1));
        recs.push(text_record(480, 480, m, &vec![120; m.len()]));
    }
    crate::metafile::rasterize(&wmf_with(1440, 720, &recs), 960).expect("raster")
}

#[test]
fn vector_arrow_draws_above_the_letter() {
    let base = draw(None);
    let (ux0, uy0, ux1, uy1) = ink(&base, |_, _| true).expect("u ink");
    assert!(uy1 >= 310 && uy0 < 320, "u sits on the baseline: {uy0}..{uy1}");
    let both = draw(Some("r"));
    let (x0, y0, x1, y1) = ink(&both, |x, y| !inked(base.get_pixel(x, y))).expect("arrow ink");
    // Above the x-height of "u", not on the baseline.
    assert!(y1 < uy0, "arrow {y0}..{y1} px is above the top of u ({uy0} px)");
    // A flat arrow about half an em (80 px) wide, not a tall box or a letter.
    let (w, h) = (x1 - x0 + 1, y1 - y0 + 1);
    assert!((56..=104).contains(&w), "arrow width {w} px, want ~80");
    assert!(h <= 40, "arrow height {h} px: flat, not a box");
    // Over the letter: its centre within the letter's span.
    let (cx, ucx) = ((x0 + x1) / 2, (ux0 + ux1) / 2);
    assert!(cx.abs_diff(ucx) <= 24, "arrow centre {cx} px over u centre {ucx} px");
    // Pointing right: the head (taller ink) is at the right end.
    let col = |x: u32| (y0..=y1).filter(|y| inked(both.get_pixel(x, *y))).count();
    assert!(col(x1 - 6) > col(x0 + 6), "head on the right");
    // Not a box outline: the corners of its bounding box are clear.
    assert!(!inked(both.get_pixel(x0, y0)) && !inked(both.get_pixel(x0, y1)), "not a box");
}

#[test]
fn hat_draws_above_the_letter() {
    let base = draw(None);
    let (_, uy0, _, _) = ink(&base, |_, _| true).expect("u ink");
    let hat = draw(Some("$"));
    let (_, _, _, y1) = ink(&hat, |x, y| !inked(base.get_pixel(x, y))).expect("hat ink");
    assert!(y1 < uy0, "hat above the letter");
}

#[test]
fn brace_pieces_join_into_one_flat_brace() {
    let mut recs = font(-240, "MT Extra", 2, 0);
    recs.push((0x0102, i16s(&[1])));
    recs.push((0x012E, i16s(&[24])));
    recs.push(text_record(240, 480, "1424443", &[120; 7]));
    let img = crate::metafile::rasterize(&wmf_with(1440, 720, &recs), 960).expect("raster");
    let (x0, y0, x1, y1) = ink(&img, |_, _| true).expect("brace ink");
    // Seven 0.5 em cells: 560 px wide, starting at 160 px; flat (well under an em tall).
    assert!(x0 <= 170 && x1 >= 710, "brace spans its cells: {x0}..{x1}");
    assert!(y1 - y0 < 80, "flat brace: {y0}..{y1}");
    // Continuous: every column of the span has ink.
    for x in (x0 + 2)..(x1 - 2) {
        assert!((y0..=y1).any(|y| inked(img.get_pixel(x, y))), "gap at x {x}");
    }
}
