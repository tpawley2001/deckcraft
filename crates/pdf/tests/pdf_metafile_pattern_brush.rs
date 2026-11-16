//! A metafile pattern brush (EMF DIB pattern brush + PATCOPY blits, the dotted table gridlines of
//! OLE previews) exports as a PDF tiling pattern (ISO 32000-1 §8.7.3.1) whose period is eight
//! metafile pixels on the page; a one-colour brush and a brush of more than two colours stay
//! plain fills.

#![allow(clippy::expect_used)]

use std::sync::Arc;

use deckcraft_model::style::PictureFill;
use deckcraft_model::{Shape, ShapeId, ShapeKind, Xfrm};
use deckcraft_pdf::{PageLayout, PdfOptions, export};

fn u32s(v: &[u32]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}

fn rec(typ: u32, payload: &[u8]) -> Vec<u8> {
    let mut p = payload.to_vec();
    while !p.len().is_multiple_of(4) {
        p.push(0);
    }
    let mut v = u32s(&[typ, (8 + p.len()) as u32]);
    v.extend(p);
    v
}

/// An EMF of 200 x 100 device pixels over a 50 x 25 mm frame.
fn emf(records: &[Vec<u8>]) -> Vec<u8> {
    let body = records.concat();
    let eof = rec(14, &u32s(&[0, 0, 0]));
    let total = 88 + body.len() + eof.len();
    let mut h = u32s(&[1, 88, 0, 0, 199, 99, 0, 0, 5000, 2500, 0x464D_4520, 0x0001_0000, total as u32, (records.len() + 1) as u32]);
    h.extend(1u16.to_le_bytes());
    h.extend(0u16.to_le_bytes());
    h.extend(u32s(&[0, 0, 0, 200, 100, 50, 25]));
    h.extend(body);
    h.extend(eof);
    h
}

/// EMR_CREATEDIBPATTERNBRUSHPT, handle 1, an 8 x 8 DIB of `bpp` with colour table `palette`.
fn brush(bpp: u16, palette: &[u32], bits: &[u8]) -> Vec<u8> {
    let mut info = u32s(&[40, 8, 8]);
    info.extend(1u16.to_le_bytes());
    info.extend(bpp.to_le_bytes());
    info.extend(u32s(&[0, bits.len() as u32, 0, 0, 0, 0]));
    info.extend(u32s(palette));
    let mut p = u32s(&[1, 0, 32, info.len() as u32, 32 + info.len() as u32, bits.len() as u32]);
    p.extend(info);
    p.extend(bits);
    rec(94, &p)
}

fn mono(rows: [u8; 8]) -> Vec<u8> {
    brush(1, &[0, 0x00FF_FFFF], &rows.iter().flat_map(|r| [*r, 0, 0, 0]).collect::<Vec<u8>>())
}

fn patcopy(x: i32, y: i32, w: i32, h: i32) -> Vec<u8> {
    let mut p = u32s(&[0, 0, 199, 99]);
    p.extend([x, y, w, h].iter().flat_map(|v| v.to_le_bytes()));
    p.extend(u32s(&[0x00F0_0021, 0, 0]));
    p.extend([1.0f32, 0.0, 0.0, 1.0, 0.0, 0.0].iter().flat_map(|v| v.to_le_bytes()));
    p.extend(u32s(&[0; 8]));
    rec(77, &p)
}

/// The PDF of a slide whose 200 x 100 pt picture (one point per metafile pixel) draws two blits
/// with `brush`.
fn pdf(brush: Vec<u8>) -> Vec<u8> {
    let file = emf(&[brush, rec(37, &u32s(&[1])), patcopy(10, 20, 100, 1), patcopy(150, 0, 1, 100)]);
    let mut p = deckcraft_model::defaults::new_presentation(None);
    let media = p.add_media("table.emf", "image/x-emf", file).expect("media");
    let s = Arc::make_mut(&mut p.slides[0]);
    s.shapes = vec![Shape {
        id: ShapeId(900),
        xfrm: Some(Xfrm::new(100.0, 100.0, 200.0, 100.0)),
        kind: ShapeKind::Picture { fill: PictureFill { media, ..Default::default() } },
        ..Default::default()
    }];
    export(&p, &PdfOptions { layout: PageLayout::Slides, dpi: 72.0, ..Default::default() }).expect("export")
}

fn count(hay: &[u8], needle: &[u8]) -> usize {
    hay.windows(needle.len()).filter(|w| *w == needle).count()
}

/// The numbers after `key` in `d` (up to `n` of them, skipping `[`).
fn numbers(d: &[u8], key: &[u8], n: usize) -> Vec<f64> {
    let Some(at) = d.windows(key.len()).position(|w| w == key) else { return vec![] };
    let rest = String::from_utf8_lossy(&d[at + key.len()..]).to_string();
    rest.split(|c: char| c.is_whitespace() || c == '[' || c == ']' || c == '/')
        .filter(|s| !s.is_empty())
        .take(n)
        .map_while(|s| s.parse().ok())
        .collect()
}

#[test]
fn checker_brush_is_a_tiling_pattern_eight_pixels_wide() {
    let pdf = pdf(mono([0xAA, 0x55, 0xAA, 0x55, 0xAA, 0x55, 0xAA, 0x55]));
    assert!(count(&pdf, b"/PatternType 1") > 0, "the dotted blits are a tiling pattern");
    let at = pdf.windows(14).position(|w| w == b"/PatternType 1").expect("pattern");
    let start = pdf[..at].windows(3).rposition(|w| w == b"obj").unwrap_or(0);
    let end = at + pdf[at..].windows(6).position(|w| w == b"stream").unwrap_or(pdf.len() - at);
    let dict = &pdf[start..end];
    let xstep = numbers(dict, b"/XStep", 1);
    let matrix = numbers(dict, b"/Matrix", 6);
    assert_eq!((xstep.len(), matrix.len()), (1, 6), "{}", String::from_utf8_lossy(dict));
    let scale = matrix[0].hypot(matrix[1]);
    assert!((xstep[0] * scale - 8.0).abs() < 0.01, "period {} pt, want 8 (one pt per pixel)", xstep[0] * scale);
}

#[test]
fn solid_brush_is_a_plain_fill() {
    assert_eq!(count(&pdf(mono([0; 8])), b"/PatternType 1"), 0);
}

#[test]
fn three_colour_brush_is_a_plain_fill() {
    let bits: Vec<u8> = (0..64).flat_map(|i| [[0u8, 0, 255], [0, 255, 0], [255, 0, 0]][i % 8 % 3]).collect();
    assert_eq!(count(&pdf(brush(24, &[], &bits)), b"/PatternType 1"), 0);
}
