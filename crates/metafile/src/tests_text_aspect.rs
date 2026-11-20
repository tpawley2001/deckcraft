//! Text under a non-uniform window-to-device mapping keeps the font's own aspect in GDI's
//! compatible graphics mode (every WMF, EMF text records with iGraphicsMode 1): glyphs scale by the
//! y scale on both axes, while dx advances and the reference point follow the mapping.

use crate::{Item, Picture, Text, parse};

fn h16(v: i32) -> Vec<u8> {
    (v as i16).to_le_bytes().to_vec()
}

/// One WMF record: size in words, function, parameters (padded to a word boundary).
fn wrec(func: u16, params: &[u8]) -> Vec<u8> {
    let mut p = params.to_vec();
    if !p.len().is_multiple_of(2) {
        p.push(0);
    }
    let words = ((6 + p.len()) / 2) as u32;
    let mut v = words.to_le_bytes().to_vec();
    v.extend(func.to_le_bytes());
    v.extend(p);
    v
}

/// A plain WMF: the standard header, the records and an end-of-file record.
fn wmf(records: &[Vec<u8>]) -> Vec<u8> {
    let body: Vec<u8> = records.concat();
    let eof = wrec(0, &[]);
    let mut f = Vec::new();
    let total = (18 + body.len() + eof.len()) / 2;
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

/// META_CREATEFONTINDIRECT for Arial with `height`, `width` and `esc` (escapement), then
/// META_SELECTOBJECT of it.
fn wfont(height: i32, width: i32, esc: i32) -> Vec<Vec<u8>> {
    let mut v = [h16(height), h16(width), h16(esc), h16(esc), h16(400)].concat();
    v.extend([0, 0, 0, 0, 0, 0, 0, 0]);
    v.extend(b"Arial\0");
    vec![wrec(0x02FB, &v), wrec(0x012D, &h16(0))]
}

/// META_EXTTEXTOUT at (0, 0) without a rectangle.
fn wtext(s: &[u8], dx: &[i32]) -> Vec<u8> {
    let mut v = [h16(0), h16(0), h16(s.len() as i32), h16(0)].concat();
    v.extend(s);
    if s.len() % 2 == 1 {
        v.push(0);
    }
    for d in dx {
        v.extend(h16(*d));
    }
    wrec(0x0A32, &v)
}

/// MM_ANISOTROPIC, window 1000 × 1000 onto a `vw` × `vh` viewport, then `records`.
fn wmf_mapped(vw: i32, vh: i32, records: &[Vec<u8>]) -> Picture {
    let mut recs = vec![wrec(0x0103, &h16(8)), wrec(0x020C, &[h16(1000), h16(1000)].concat()), wrec(0x020E, &[h16(vh), h16(vw)].concat())];
    recs.extend(records.iter().cloned());
    parse(&wmf(&recs)).unwrap()
}

fn text(p: &Picture) -> &Text {
    p.items
        .iter()
        .find_map(|i| match i {
            Item::Text(t) => Some(t.as_ref()),
            _ => None,
        })
        .unwrap()
}

/// Device length of one text unit along the baseline as the glyph outlines are drawn, and across it.
fn glyph_scales(t: &Text) -> (f64, f64) {
    let [a, b, c, d, ..] = t.transform;
    (a.hypot(b) * t.glyph_x_scale, c.hypot(d))
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

#[test]
fn compatible_mode_with_dx_draws_glyphs_at_the_y_scale_and_places_them_by_x() {
    let mut recs = wfont(-100, 0, 0);
    recs.push(wtext(b"AB", &[60, 60]));
    let p = wmf_mapped(200, 100, &recs);
    let t = text(&p);
    let (gx, gy) = glyph_scales(t);
    assert!(near(gx, 0.1) && near(gy, 0.1), "glyphs {gx} × {gy}, {:?} {}", t.transform, t.glyph_x_scale);
    // The dx advances follow the x scale: characters start at device x 0 and 12.
    assert_eq!(t.dx, vec![60.0, 60.0]);
    assert!(near(t.transform[4], 0.0));
    assert!(near(t.transform[4] + t.transform[0] * f64::from(t.dx[0]), 12.0), "{:?}", t.transform);
}

#[test]
fn compatible_mode_without_dx_takes_the_fonts_advances_at_the_y_scale() {
    let mut recs = wfont(-100, 0, 0);
    recs.push(wtext(b"AB", &[]));
    let p = wmf_mapped(200, 100, &recs);
    let t = text(&p);
    assert!(t.dx.is_empty());
    // The renderer scales both outlines and the font's own advances by the glyph x scale.
    let (gx, gy) = glyph_scales(t);
    assert!(near(gx, 0.1) && near(gy, 0.1), "glyphs {gx} × {gy}");
}

#[test]
fn a_logfont_width_keeps_todays_scaling() {
    let mut recs = wfont(-100, 50, 0);
    recs.push(wtext(b"AB", &[]));
    let p = wmf_mapped(200, 100, &recs);
    let t = text(&p);
    assert_eq!(t.glyph_x_scale, 1.0);
    let [a, b, c, d, ..] = t.transform;
    assert!(near(a, 0.2) && near(b, 0.0) && near(c, 0.0) && near(d, 0.1), "{:?}", t.transform);
}

#[test]
fn a_uniform_mapping_is_unchanged() {
    let mut recs = wfont(-100, 0, 0);
    recs.push(wtext(b"AB", &[60, 60]));
    let p = wmf_mapped(100, 100, &recs);
    let t = text(&p);
    assert_eq!(t.glyph_x_scale, 1.0);
    let (gx, gy) = glyph_scales(t);
    assert!(near(gx, 0.1) && near(gy, 0.1));
}

#[test]
fn escapement_keeps_glyphs_uniform() {
    let mut recs = wfont(-100, 0, 900);
    recs.push(wtext(b"AB", &[]));
    let p = wmf_mapped(200, 100, &recs);
    let t = text(&p);
    let [a, b, c, d, ..] = t.transform;
    // The baseline runs up the picture; glyphs are 0.1 device units per text unit on both axes.
    assert!(near(a, 0.0) && b < 0.0 && c > 0.0 && near(d, 0.0), "{:?}", t.transform);
    let (gx, gy) = glyph_scales(t);
    assert!(near(gx, 0.1) && near(gy, 0.1), "glyphs {gx} × {gy}");
}

/// One EMF record: type, size in bytes (payload padded to 4), payload.
fn erec(typ: u32, payload: &[u8]) -> Vec<u8> {
    let mut p = payload.to_vec();
    while !p.len().is_multiple_of(4) {
        p.push(0);
    }
    let mut v = typ.to_le_bytes().to_vec();
    v.extend(((8 + p.len()) as u32).to_le_bytes());
    v.extend(p);
    v
}

fn e32(v: i32) -> Vec<u8> {
    v.to_le_bytes().to_vec()
}

/// An EMF (bounds 0..200 × 0..100 device units, frame 0..5000 × 0..2500) with `records`.
fn emf(records: &[Vec<u8>]) -> Vec<u8> {
    let body: Vec<u8> = records.concat();
    let eof = erec(14, &[0; 12]);
    let total = 88 + body.len() + eof.len();
    let mut h = Vec::new();
    for v in [1, 88, 0, 0, 200, 100, 0, 0, 5000, 2500, 0x464D_4520, 0x0001_0000, total as i32, records.len() as i32 + 1] {
        h.extend(e32(v));
    }
    h.extend([1, 0, 0, 0]);
    h.extend([0u8; 12]);
    for v in [1000, 500, 250, 125] {
        h.extend(e32(v));
    }
    h.extend(body);
    h.extend(eof);
    h
}

/// EMR_EXTTEXTOUTW of "AB" at (0, 0) under ETO_NO_RECT with dx [60, 60] and `mode` as iGraphicsMode.
fn etext(mode: u32) -> Vec<u8> {
    let mut v = vec![0u8; 16];
    v.extend(mode.to_le_bytes());
    v.extend(1f32.to_le_bytes());
    v.extend(1f32.to_le_bytes());
    // EmrText: reference, count, string offset, options (ETO_NO_RECT), dx offset.
    for x in [0u32, 0, 2, 60, 0x100, 64] {
        v.extend(x.to_le_bytes());
    }
    v.extend([0x41, 0, 0x42, 0]);
    for d in [60i32, 60] {
        v.extend(d.to_le_bytes());
    }
    erec(84, &v)
}

fn emf_text(mode: u32) -> Picture {
    let mut font = [1, -100, 0, 0, 0, 400].iter().flat_map(|v| e32(*v)).collect::<Vec<u8>>();
    font.extend([0u8; 8]);
    let mut name: Vec<u8> = "Arial".encode_utf16().flat_map(u16::to_le_bytes).collect();
    name.resize(64, 0);
    font.extend(name);
    let recs = [
        erec(17, &e32(8)),
        erec(9, &[e32(1000), e32(1000)].concat()),
        erec(11, &[e32(200), e32(100)].concat()),
        erec(82, &font),
        erec(37, &e32(1)),
        etext(mode),
    ];
    parse(&emf(&recs)).unwrap()
}

#[test]
fn emf_advanced_mode_keeps_the_full_transform_and_compatible_mode_does_not() {
    let p = emf_text(2);
    let t = text(&p);
    assert_eq!(t.glyph_x_scale, 1.0, "GM_ADVANCED: {:?}", t.transform);
    let [a, _, _, d, ..] = t.transform;
    assert!(near(a / d, 2.0), "{:?}", t.transform);
    // The same record in GM_COMPATIBLE keeps the font's aspect.
    let p = emf_text(1);
    let t = text(&p);
    let (gx, gy) = glyph_scales(t);
    assert!(near(t.glyph_x_scale, 0.5) && near(gx, gy), "{gx} × {gy}, {:?}", t.transform);
}
