//! Vector PDF export of tiled picture fills (`a:blipFill` + `a:tile`, ECMA-376 Part 1 §20.1.8.58):
//! written as one PDF tiling pattern (ISO 32000-1 §8.7.3.1) over a single embedded picture, as
//! PowerPoint's PDF export does, not one image drawing per tile nor a raster of the whole fill.

use std::sync::Arc;

use super::*;
use deckcraft_model::style::{Fill as ShapeFill, PictureFill, PictureMode};
use deckcraft_model::{Shape, ShapeId, Xfrm};

/// An 8 x 8 PNG: a red top-left quarter on blue, so mirrored tiles differ from repeated ones.
fn png8() -> Vec<u8> {
    let mut pixels = Vec::with_capacity(8 * 8 * 4);
    for y in 0..8 {
        for x in 0..8 {
            pixels.extend_from_slice(if x < 4 && y < 4 { &[255, 0, 0, 255] } else { &[0, 0, 255, 255] });
        }
    }
    deckcraft_render::Image { width: 8, height: 8, pixels }.to_png()
}

fn pdf_of(mode: PictureMode) -> Vec<u8> {
    let mut p = deckcraft_model::defaults::new_presentation(None);
    let media = p.add_media("tile.png", "image/png", png8()).expect("media");
    let s = Arc::make_mut(&mut p.slides[0]);
    s.shapes.clear();
    let fill = ShapeFill::Picture(PictureFill { media, mode, ..Default::default() });
    s.shapes.push(Shape { id: ShapeId(900), xfrm: Some(Xfrm::new(100.0, 100.0, 300.0, 200.0)), fill: Some(fill), ..Default::default() });
    let o = PdfOptions { layout: PageLayout::Slides, dpi: 72.0, ..Default::default() };
    export_with(&p, &o, false).expect("export")
}

fn tile(scale: f64, flip: &str) -> PictureMode {
    PictureMode::Tile { tx: 0.0, ty: 0.0, sx: scale, sy: scale, flip: flip.into(), align: "tl".into() }
}

fn count(hay: &[u8], needle: &[u8]) -> usize {
    hay.windows(needle.len()).filter(|w| *w == needle).count()
}

/// (width, height) of every image XObject, soft masks included.
fn images(pdf: &[u8]) -> Vec<(u32, u32)> {
    let num = |d: &[u8], key: &[u8]| -> u32 {
        let Some(at) = d.windows(key.len()).position(|w| w == key) else { return 0 };
        d[at + key.len()..]
            .iter()
            .skip_while(|c| c.is_ascii_whitespace())
            .take_while(|c| c.is_ascii_digit())
            .fold(0, |n, c| n * 10 + (c - b'0') as u32)
    };
    let key = b"/Subtype/Image";
    let mut out = vec![];
    for (at, _) in pdf.windows(key.len()).enumerate().filter(|(_, w)| *w == key) {
        let start = pdf[..at].windows(3).rposition(|w| w == b"obj").unwrap_or(0);
        let end = at + pdf[at..].windows(6).position(|w| w == b"stream").unwrap_or(0);
        let d = &pdf[start..end];
        out.push((num(d, b"/Width"), num(d, b"/Height")));
    }
    out
}

#[test]
fn tiled_picture_is_a_tiling_pattern() {
    // 8 px at 96 dpi = 6 pt tiles: 50 x 34 of them over 300 x 200 pt.
    let pdf = pdf_of(tile(1.0, "none"));
    assert!(count(&pdf, b"/PatternType 1") > 0, "the tiled fill is a tiling pattern");
    assert_eq!(images(&pdf), vec![(8, 8)], "the picture is embedded once, at its own size");
}

#[test]
fn many_small_tiles_are_still_a_pattern_not_a_raster() {
    // 0.6 pt tiles: ~167,000 of them, past the per-tile drawing limit that rasterizes today.
    let pdf = pdf_of(tile(0.1, "none"));
    assert!(count(&pdf, b"/PatternType 1") > 0, "the tiled fill is a tiling pattern");
    assert_eq!(images(&pdf), vec![(8, 8)], "no raster of the whole fill");
}

#[test]
fn mirrored_tiles_are_a_pattern_over_one_picture() {
    let pdf = pdf_of(tile(1.0, "xy"));
    assert!(count(&pdf, b"/PatternType 1") > 0, "the mirrored tiled fill is a tiling pattern");
    assert_eq!(images(&pdf), vec![(8, 8)], "mirrored copies reuse the one picture");
}

#[test]
fn stretched_picture_fill_is_a_plain_image() {
    // Guard: a stretched picture fill is one picture, no pattern.
    let pdf = pdf_of(PictureMode::Stretch { fill_rect: [0.0; 4] });
    assert_eq!(count(&pdf, b"/PatternType 1"), 0);
    assert_eq!(images(&pdf), vec![(8, 8)]);
}
