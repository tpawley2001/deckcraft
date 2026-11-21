//! Vector PDF export anchors a tiled picture fill's pattern at the tile origin: the pattern
//! `/Matrix` translation is the origin in page space and the cell spans one period upward from it,
//! as PowerPoint's PDF export writes it. Anchored one period lower (the cell's far corner), the
//! lattice is the same, but viewers phase small cells differently.

use std::sync::Arc;

use super::*;
use deckcraft_model::style::{Fill as ShapeFill, PictureFill, PictureMode};
use deckcraft_model::{Shape, ShapeId, Xfrm};
use hayro_syntax::object::{Array, Dict, Number, Stream};

/// A `px` x `px` PNG at `dpi`.
fn png(px: u32, dpi: f64) -> Vec<u8> {
    let mut pixels = Vec::with_capacity((px * px * 4) as usize);
    for y in 0..px {
        for x in 0..px {
            pixels.extend_from_slice(if (x + y) % 2 == 0 { &[255, 0, 0, 255] } else { &[0, 0, 255, 255] });
        }
    }
    deckcraft_render::Image { width: px, height: px, pixels }.to_png_at(dpi)
}

/// The pattern `/Matrix` and page height for a full-slide rectangle tiled from its top-left corner.
fn matrix(px: u32, dpi: f64, flip: &str) -> ([f64; 6], f64) {
    let mut p = deckcraft_model::defaults::new_presentation(None);
    let (w, h) = (p.slide_size.width, p.slide_size.height);
    let media = p.add_media("tile.png", "image/png", png(px, dpi)).expect("media");
    let s = Arc::make_mut(&mut p.slides[0]);
    s.shapes.clear();
    let mode = PictureMode::Tile { tx: 0.0, ty: 0.0, sx: 1.0, sy: 1.0, flip: flip.into(), align: "tl".into() };
    let fill = ShapeFill::Picture(PictureFill { media, mode, ..Default::default() });
    s.shapes.push(Shape { id: ShapeId(900), xfrm: Some(Xfrm::new(0.0, 0.0, w, h)), fill: Some(fill), ..Default::default() });
    let o = PdfOptions { layout: PageLayout::Slides, dpi: 72.0, ..Default::default() };
    let bytes = export_with(&p, &o, false).expect("export");
    let doc = hayro_syntax::Pdf::new(bytes).expect("pdf");
    let page = &doc.pages()[0];
    let mb: Vec<f64> = page.raw().get::<Array>(b"MediaBox").expect("media box").iter::<Number>().map(|n| n.as_f64()).collect();
    let resources = page.raw().get::<Dict>(b"Resources").expect("resources");
    let patterns = resources.get::<Dict>(b"Pattern").expect("a pattern");
    let key = patterns.keys().next().expect("one tiling pattern");
    let pat = patterns.get::<Stream>(key).expect("pattern stream");
    let m: Vec<f64> = pat.dict().get::<Array>(b"Matrix").expect("matrix").iter::<Number>().map(|n| n.as_f64()).collect();
    ([m[0], m[1], m[2], m[3], m[4], m[5]], mb[3] - mb[1])
}

#[test]
fn small_tile_pattern_is_anchored_at_the_tile_origin() {
    // 5 px at 144 dpi = 2.5 pt: the cell is scaled by 0.5 and starts at the slide's top-left.
    let (m, page_h) = matrix(5, 144.0, "none");
    assert!((m[3] - 0.5).abs() < 1e-3, "pattern /Matrix {m:?}, want d = 0.5 (upright)");
    assert!(m[4].abs() < 1e-3 && (m[5] - page_h).abs() < 1e-3, "pattern /Matrix {m:?}, want the origin (0, {page_h})");
}

#[test]
fn mirrored_tile_pattern_is_anchored_at_the_tile_origin() {
    for flip in ["x", "y", "xy"] {
        let (m, page_h) = matrix(128, 75.0, flip);
        assert!(m[3] > 0.0 && m[4].abs() < 1e-3 && (m[5] - page_h).abs() < 1e-3, "flip {flip}: pattern /Matrix {m:?}, want the origin (0, {page_h})");
    }
}
