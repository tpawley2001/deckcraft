//! Vector PDF export of tiled picture fills keeps the tile's exact size (the picture's natural size
//! from its own resolution, times the tile scale), as PowerPoint's PDF export does. Rounding it to
//! whole points made a 122.88 pt tile 123 pt, and the texture drifted across the slide.

use std::sync::Arc;

use super::*;
use deckcraft_model::style::{Fill as ShapeFill, PictureFill, PictureMode};
use deckcraft_model::{Shape, ShapeId, Xfrm};
use hayro_syntax::object::{Array, Dict, Number, Stream};

/// A `size` x `size` PNG, saying `dpi` dots per inch when given (no `pHYs` otherwise).
fn png(size: u32, dpi: Option<f64>) -> Vec<u8> {
    let mut pixels = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            pixels.extend_from_slice(if (x + y) % 3 == 0 { &[255, 0, 0, 255] } else { &[0, 0, 255, 255] });
        }
    }
    let img = deckcraft_render::Image { width: size, height: size, pixels };
    match dpi {
        Some(d) => img.to_png_at(d),
        None => img.to_png(),
    }
}

/// A full-slide rectangle tiled with `pic` at scale `scale`, aligned top-left, exported as vector PDF.
fn pdf_of(pic: Vec<u8>, scale: f64) -> Vec<u8> {
    let mut p = deckcraft_model::defaults::new_presentation(None);
    let (w, h) = (p.slide_size.width, p.slide_size.height);
    let media = p.add_media("tile.png", "image/png", pic).expect("media");
    let s = Arc::make_mut(&mut p.slides[0]);
    s.shapes.clear();
    let mode = PictureMode::Tile { tx: 0.0, ty: 0.0, sx: scale, sy: scale, flip: "none".into(), align: "tl".into() };
    let fill = ShapeFill::Picture(PictureFill { media, mode, ..Default::default() });
    s.shapes.push(Shape { id: ShapeId(900), xfrm: Some(Xfrm::new(0.0, 0.0, w, h)), fill: Some(fill), ..Default::default() });
    let o = PdfOptions { layout: PageLayout::Slides, dpi: 72.0, ..Default::default() };
    export_with(&p, &o, false).expect("export")
}

/// The numbers before the last `cm` ahead of the first `Do` in a content stream.
fn image_cm(content: &[u8]) -> Vec<f64> {
    // Operators and names may touch (`cm/x0 Do`): split before every name too.
    let text = String::from_utf8_lossy(content).replace('/', " /");
    let toks: Vec<&str> = text.split_ascii_whitespace().collect();
    let end = toks.iter().position(|t| *t == "Do").expect("the pattern draws the image");
    let cm = toks[..end].iter().rposition(|t| *t == "cm").expect("the image is placed with cm");
    toks[cm - 6..cm].iter().map(|t| t.parse().expect("number")).collect()
}

/// The effective (width, height) of the one tiling pattern's cell in page units, and the drawn
/// image's (width, height) in the same units.
fn cell_and_image(bytes: Vec<u8>) -> ((f64, f64), (f64, f64)) {
    let pdf = hayro_syntax::Pdf::new(bytes).expect("pdf");
    let page = &pdf.pages()[0];
    let resources = page.raw().get::<Dict>(b"Resources").expect("resources");
    let patterns = resources.get::<Dict>(b"Pattern").expect("a pattern");
    let keys: Vec<_> = patterns.keys().collect();
    assert_eq!(keys.len(), 1, "one tiling pattern");
    let pat = patterns.get::<Stream>(keys[0].clone()).expect("pattern stream");
    let d = pat.dict();
    let num = |k: &[u8]| d.get::<Number>(k).expect("step").as_f64();
    let (xs, ys) = (num(b"XStep"), num(b"YStep"));
    let m: Vec<f64> = d.get::<Array>(b"Matrix").map_or(vec![1.0, 0.0, 0.0, 1.0, 0.0, 0.0], |a| a.iter::<Number>().map(|n| n.as_f64()).collect());
    let (mx, my) = (m[0].hypot(m[1]), m[2].hypot(m[3]));
    let cm = image_cm(&pat.decoded().expect("decoded"));
    ((xs * mx, ys * my), (cm[0].hypot(cm[1]) * mx, cm[2].hypot(cm[3]) * my))
}

fn assert_tile(pic: Vec<u8>, scale: f64, want: f64) {
    let ((cw, ch), (iw, ih)) = cell_and_image(pdf_of(pic, scale));
    for (what, v) in [("cell width", cw), ("cell height", ch), ("image width", iw), ("image height", ih)] {
        assert!((v - want).abs() < 0.01, "{what}: {v} pt, want {want} pt");
    }
}

#[test]
fn texture_at_75_dpi_tiles_at_its_exact_size() {
    // 128 px at 75 dpi = 128 * 72 / 75 = 122.88 pt, not 123.
    assert_tile(png(128, Some(75.0)), 1.0, 122.88);
}

#[test]
fn texture_at_96_dpi_tiles_unchanged() {
    // 100 px with no resolution: 96 dpi, 75 pt.
    assert_tile(png(100, None), 1.0, 75.0);
}

#[test]
fn half_scale_texture_at_75_dpi_keeps_the_exact_size() {
    assert_tile(png(128, Some(75.0)), 0.5, 61.44);
}
