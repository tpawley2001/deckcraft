//! Vector PDF export draws a cropped picture's cut pixels stretched over the picture's frame exactly
//! (ECMA-376 Part 1 §20.1.8.55 `srcRect`), as PowerPoint's Export to PDF does, even when a crop edge
//! falls inside a source pixel and the cut is rounded to whole pixels.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use super::*;
use deckcraft_model::style::PictureFill;
use deckcraft_model::{Shape, ShapeId, ShapeKind, Xfrm};

/// The picture frame (points, slide space).
const FRAME: (f64, f64, f64, f64) = (100.0, 100.0, 320.0, 240.0);

fn png() -> Vec<u8> {
    let px: Vec<u8> = (0..64 * 48).flat_map(|i| [(i % 64 * 4) as u8, (i / 64 * 5) as u8, 128, 255]).collect();
    deckcraft_render::Image { width: 64, height: 48, pixels: px }.to_png()
}

fn pdf_of(crop: [f64; 4]) -> Vec<u8> {
    let mut p = deckcraft_model::defaults::new_presentation(None);
    let media = p.add_media("shot.png", "image/png", png()).expect("media");
    let s = Arc::make_mut(&mut p.slides[0]);
    s.shapes.clear();
    s.shapes.push(Shape {
        id: ShapeId(900),
        xfrm: Some(Xfrm::new(FRAME.0, FRAME.1, FRAME.2, FRAME.3)),
        kind: ShapeKind::Picture { fill: PictureFill { media, crop, ..Default::default() } },
        ..Default::default()
    });
    let o = PdfOptions { layout: PageLayout::Slides, dpi: 72.0, ..Default::default() };
    export_with(&p, &o, false).expect("export")
}

fn mul(a: [f64; 6], b: [f64; 6]) -> [f64; 6] {
    // a then b (PDF row-vector convention: new CTM = cm x CTM).
    [
        a[0] * b[0] + a[1] * b[2],
        a[0] * b[1] + a[1] * b[3],
        a[2] * b[0] + a[3] * b[2],
        a[2] * b[1] + a[3] * b[3],
        a[4] * b[0] + a[5] * b[2] + b[4],
        a[4] * b[1] + a[5] * b[3] + b[5],
    ]
}

/// The (left, bottom, width, height) in page points of every image drawn in an uncompressed content stream: the CTM at
/// its `Do` applied to the unit square. Streams that don't parse as content are skipped.
fn drawn_image_boxes(pdf: &[u8]) -> Vec<(f64, f64, f64, f64)> {
    let text = String::from_utf8_lossy(pdf);
    let mut out = vec![];
    for part in text.split("stream").skip(1) {
        let body = part.split("endstream").next().unwrap_or("");
        if !body.contains(" Do") {
            continue;
        }
        let body = body.replace('/', " /");
        let toks: Vec<&str> = body.split_whitespace().collect();
        let mut ctm = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
        let mut stack = vec![];
        for (i, t) in toks.iter().enumerate() {
            match *t {
                "q" => stack.push(ctm),
                "Q" => ctm = stack.pop().unwrap_or(ctm),
                "cm" if i >= 6 => {
                    let v: Vec<f64> = toks[i - 6..i].iter().filter_map(|s| s.parse().ok()).collect();
                    if v.len() == 6 {
                        ctm = mul([v[0], v[1], v[2], v[3], v[4], v[5]], ctm);
                    }
                }
                "Do" => {
                    // Unrotated images only: the unit square spans ctm[4]..ctm[4]+ctm[0] etc.
                    let (x0, x1) = (ctm[4].min(ctm[4] + ctm[0]), ctm[4].max(ctm[4] + ctm[0]));
                    let (y0, y1) = (ctm[5].min(ctm[5] + ctm[3]), ctm[5].max(ctm[5] + ctm[3]));
                    out.push((x0, y0, x1 - x0, y1 - y0));
                }
                _ => {}
            }
        }
    }
    out
}

fn assert_fills_frame(crop: [f64; 4]) {
    let boxes = drawn_image_boxes(&pdf_of(crop));
    assert!(!boxes.is_empty(), "no image drawn for crop {crop:?}");
    let (x, y, w, h) = boxes[boxes.len() - 1];
    // The page is 540 pt tall with y up: the frame's bottom edge is at 540 - top - height.
    let want = (FRAME.0, 540.0 - FRAME.1 - FRAME.3, FRAME.2, FRAME.3);
    let close = (x - want.0).abs() < 0.01 && (y - want.1).abs() < 0.01 && (w - want.2).abs() < 0.01 && (h - want.3).abs() < 0.01;
    assert!(close, "crop {crop:?}: drawn at ({x:.3}, {y:.3}) {w:.3} x {h:.3} pt, frame {want:?}");
}

#[test]
fn a_right_crop_inside_a_pixel_still_fills_the_frame() {
    // 0.13902 x 64 = 8.897 px: the cut is rounded to 9 px.
    assert_fills_frame([0.0, 0.0, 0.13902, 0.0]);
}

#[test]
fn left_top_and_bottom_crops_inside_a_pixel_fill_the_frame() {
    assert_fills_frame([0.1, 0.0, 0.0, 0.0]); // 6.4 px
    assert_fills_frame([0.0, 0.3, 0.0, 0.0]); // 14.4 px
    assert_fills_frame([0.0, 0.0, 0.0, 0.07]); // 3.36 px
    assert_fills_frame([0.1, 0.3, 0.13902, 0.07]);
}

/// Guard: a crop on whole pixels fills the frame too.
#[test]
fn a_whole_pixel_crop_fills_the_frame() {
    assert_fills_frame([0.25, 0.0, 0.0, 0.125]);
}
