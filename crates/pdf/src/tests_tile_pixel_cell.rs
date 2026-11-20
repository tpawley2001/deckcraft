//! Vector PDF export writes a tiled picture fill's pattern cell in the image's own pixel units
//! (`/BBox [0 0 W H]`, steps W and H) with the tile size carried by the pattern `/Matrix`, and fills
//! the area without a y-flipping `cm` in force, as PowerPoint's PDF export does. With the cell in
//! points and the fill under a flipped CTM, viewers snap the pattern phase half a device pixel off,
//! shifting whole texture backgrounds by one pixel row at low resolutions.

use std::sync::Arc;

use super::*;
use deckcraft_model::style::{Fill as ShapeFill, PictureFill, PictureMode};
use deckcraft_model::{Shape, ShapeId, Xfrm};
use hayro_syntax::object::{Array, Dict, Number, Stream};

/// A 128 x 128 PNG at 75 dpi (122.88 pt).
fn png() -> Vec<u8> {
    let mut pixels = Vec::with_capacity(128 * 128 * 4);
    for y in 0..128u32 {
        for x in 0..128u32 {
            pixels.extend_from_slice(if (x + y) % 3 == 0 { &[255, 0, 0, 255] } else { &[0, 0, 255, 255] });
        }
    }
    deckcraft_render::Image { width: 128, height: 128, pixels }.to_png_at(75.0)
}

/// A full-slide rectangle tiled top-left with the texture; returns the PDF and the page height in pt.
fn pdf() -> (Vec<u8>, f64) {
    let mut p = deckcraft_model::defaults::new_presentation(None);
    let (w, h) = (p.slide_size.width, p.slide_size.height);
    let media = p.add_media("tile.png", "image/png", png()).expect("media");
    let s = Arc::make_mut(&mut p.slides[0]);
    s.shapes.clear();
    let mode = PictureMode::Tile { tx: 0.0, ty: 0.0, sx: 1.0, sy: 1.0, flip: "none".into(), align: "tl".into() };
    let fill = ShapeFill::Picture(PictureFill { media, mode, ..Default::default() });
    s.shapes.push(Shape { id: ShapeId(900), xfrm: Some(Xfrm::new(0.0, 0.0, w, h)), fill: Some(fill), ..Default::default() });
    let o = PdfOptions { layout: PageLayout::Slides, dpi: 72.0, ..Default::default() };
    let bytes = export_with(&p, &o, false).expect("export");
    // The page height from the first /MediaBox [x0 y0 x1 y1].
    let text = String::from_utf8_lossy(&bytes);
    let at = text.find("/MediaBox").expect("a media box");
    let open = at + text[at..].find('[').expect("[");
    let close = open + text[open..].find(']').expect("]");
    let v: Vec<f64> = text[open + 1..close].split_ascii_whitespace().map(|t| t.parse().expect("number")).collect();
    let page_h = v[3] - v[1];
    (bytes, page_h)
}

/// The six numbers before the last `cm` ahead of the first `Do`.
fn image_cm(content: &[u8]) -> [f64; 6] {
    let text = String::from_utf8_lossy(content).replace('/', " /");
    let toks: Vec<&str> = text.split_ascii_whitespace().collect();
    let end = toks.iter().position(|t| *t == "Do").expect("the pattern draws the image");
    let cm = toks[..end].iter().rposition(|t| *t == "cm").expect("the image is placed with cm");
    let v: Vec<f64> = toks[cm - 6..cm].iter().map(|t| t.parse().expect("number")).collect();
    [v[0], v[1], v[2], v[3], v[4], v[5]]
}

/// PDF matrix product `a x b` (apply `a` first, then `b`).
fn mul(a: [f64; 6], b: [f64; 6]) -> [f64; 6] {
    [
        a[0] * b[0] + a[1] * b[2],
        a[0] * b[1] + a[1] * b[3],
        a[2] * b[0] + a[3] * b[2],
        a[2] * b[1] + a[3] * b[3],
        a[4] * b[0] + a[5] * b[2] + b[4],
        a[4] * b[1] + a[5] * b[3] + b[5],
    ]
}

/// The pattern's `/Matrix`, `/BBox`, `/XStep`, `/YStep` and the image's `cm` inside the cell, and the
/// page content stream.
fn pattern(bytes: Vec<u8>) -> ([f64; 6], Vec<f64>, (f64, f64), [f64; 6], Vec<u8>) {
    let doc = hayro_syntax::Pdf::new(bytes).expect("pdf");
    let page = &doc.pages()[0];
    let resources = page.raw().get::<Dict>(b"Resources").expect("resources");
    let patterns = resources.get::<Dict>(b"Pattern").expect("a pattern");
    let keys: Vec<_> = patterns.keys().collect();
    assert_eq!(keys.len(), 1, "one tiling pattern");
    let pat = patterns.get::<Stream>(keys[0].clone()).expect("pattern stream");
    let d = pat.dict();
    let m: Vec<f64> = d.get::<Array>(b"Matrix").map_or(vec![1.0, 0.0, 0.0, 1.0, 0.0, 0.0], |a| a.iter::<Number>().map(|n| n.as_f64()).collect());
    let bbox: Vec<f64> = d.get::<Array>(b"BBox").expect("bbox").iter::<Number>().map(|n| n.as_f64()).collect();
    let step = (d.get::<Number>(b"XStep").expect("xstep").as_f64(), d.get::<Number>(b"YStep").expect("ystep").as_f64());
    let content = page.raw().get::<Stream>(b"Contents").expect("one content stream").decoded().expect("content").into_owned();
    ([m[0], m[1], m[2], m[3], m[4], m[5]], bbox, step, image_cm(&pat.decoded().expect("decoded")), content)
}

/// The CTM in force at the first fill operator after the pattern colour is set (`scn`/`sc` following
/// `/Pattern cs`), tracking `q`, `Q` and `cm` from the start of the page content.
fn ctm_at_pattern_fill(content: &[u8]) -> [f64; 6] {
    let text = String::from_utf8_lossy(content).replace('/', " /");
    let toks: Vec<&str> = text.split_ascii_whitespace().collect();
    let mut stack = vec![[1.0, 0.0, 0.0, 1.0, 0.0, 0.0]];
    let mut pattern_set = false;
    for (k, t) in toks.iter().enumerate() {
        match *t {
            "q" => stack.push(*stack.last().expect("ctm")),
            "Q" => {
                stack.pop();
            }
            "cm" => {
                let v: Vec<f64> = toks[k - 6..k].iter().map(|t| t.parse().expect("number")).collect();
                let top = stack.last_mut().expect("ctm");
                *top = mul([v[0], v[1], v[2], v[3], v[4], v[5]], *top);
            }
            "cs" if toks[k - 1] == "/Pattern" => pattern_set = true,
            "f" | "f*" | "F" | "B" | "B*" if pattern_set => return *stack.last().expect("ctm"),
            _ => {}
        }
    }
    panic!("no fill with the pattern colour in the page content");
}

#[test]
fn picture_pattern_cell_is_in_image_pixels() {
    let (m, bbox, step, _, _) = pattern(pdf().0);
    assert_eq!(bbox.len(), 4, "/BBox {bbox:?}");
    for (got, want) in bbox.iter().zip([0.0, 0.0, 128.0, 128.0]) {
        assert!((got - want).abs() < 1e-6, "/BBox {bbox:?}: the cell spans the image's 128 x 128 pixels");
    }
    assert!((step.0 - 128.0).abs() < 1e-6 && (step.1 - 128.0).abs() < 1e-6, "/XStep /YStep {step:?}, want 128 128");
    // 128 px at 75 dpi = 122.88 pt, so the matrix scales the pixel cell by 0.96.
    assert!((m[0] - 0.96).abs() < 1e-6 && (m[3] - 0.96).abs() < 1e-6, "pattern /Matrix {m:?}, want scale 0.96 (upright)");
}

#[test]
fn pixel_cell_keeps_the_image_on_the_same_page_area() {
    let (bytes, page_h) = pdf();
    let (m, _, _, cm, _) = pattern(bytes);
    let c = mul(cm, m);
    let want = [122.88, 0.0, 0.0, 122.88, 0.0, page_h - 122.88];
    // Entries 0-4 exactly; the y offset only up to whole cell periods (122.88 pt): the tile lattice on the
    // page is what matters, and PowerPoint anchors the matrix at the tile origin (one period above).
    for (k, (got, want)) in c.iter().zip(want).enumerate() {
        let off = if k == 5 { (got - want).rem_euclid(122.88) } else { (got - want).abs() };
        let off = off.min((122.88 - off).abs());
        assert!(off < 0.01, "image placement on the page {c:?}, want {want:?} (entry {k}, modulo the cell period for 5)");
    }
}

#[test]
fn pattern_area_is_filled_without_a_flipped_ctm() {
    let (_, _, _, _, content) = pattern(pdf().0);
    let ctm = ctm_at_pattern_fill(&content);
    assert!(ctm[3] > 0.0, "the pattern fill runs under CTM {ctm:?}; PowerPoint fills patterns in upright page space");
}
