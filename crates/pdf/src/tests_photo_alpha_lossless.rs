//! A photographic picture with any translucent pixel (here only a transparent border, as on a cut-out
//! logo or photo) is embedded losslessly with an image soft mask in vector PDF export, whole or
//! cropped; only fully opaque photographic pictures become JPEGs.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use super::*;
use deckcraft_model::style::PictureFill;
use deckcraft_model::{Shape, ShapeId, ShapeKind, Xfrm};

/// A 400 x 300 noisy photo (thousands of colours); a 10 px border is fully transparent when `border`.
fn png(border: bool) -> Vec<u8> {
    let (w, h) = (400u32, 300u32);
    let mut seed = 777u32;
    let px: Vec<u8> = (0..w * h)
        .flat_map(|i| {
            let (x, y) = (i % w, i / w);
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
            let n = (seed >> 16) as u8 % 24;
            let edge = x < 10 || y < 10 || x >= w - 10 || y >= h - 10;
            let a = if border && edge { 0 } else { 255 };
            [(x * 255 / w) as u8 ^ n, (y * 255 / h) as u8 ^ n, ((x + y) % 256) as u8, a]
        })
        .collect();
    deckcraft_render::Image { width: w, height: h, pixels: px }.to_png()
}

fn pdf_of(data: Vec<u8>, crop: [f64; 4]) -> Vec<u8> {
    let mut p = deckcraft_model::defaults::new_presentation(None);
    let media = p.add_media("picture.png", "image/png", data).expect("media");
    let s = Arc::make_mut(&mut p.slides[0]);
    s.shapes.clear();
    s.shapes.push(Shape {
        id: ShapeId(902),
        xfrm: Some(Xfrm::new(100.0, 100.0, 400.0, 300.0)),
        kind: ShapeKind::Picture { fill: PictureFill { media, crop, ..Default::default() } },
        ..Default::default()
    });
    let o = PdfOptions { layout: PageLayout::Slides, dpi: 72.0, ..Default::default() };
    export_with(&p, &o, false).expect("export")
}

fn count(hay: &[u8], needle: &[u8]) -> usize {
    hay.windows(needle.len()).filter(|w| *w == needle).count()
}

#[test]
fn photo_with_transparent_border_stays_lossless() {
    let pdf = pdf_of(png(true), [0.0; 4]);
    assert_eq!(count(&pdf, b"/DCTDecode"), 0, "translucent pixels: never a JPEG");
    assert_eq!(count(&pdf, b"/SMask"), 1, "the image carries its alpha");
    assert_eq!(count(&pdf, b"/Luminosity"), 0, "no graphics-state luminosity mask");
}

#[test]
fn cropped_photo_with_transparent_border_stays_lossless() {
    // The crop keeps part of the transparent left border.
    let pdf = pdf_of(png(true), [0.0, 0.25, 0.25, 0.25]);
    assert_eq!(count(&pdf, b"/DCTDecode"), 0, "translucent cut: never a JPEG");
    assert_eq!(count(&pdf, b"/SMask"), 1, "the cut carries its alpha");
    assert_eq!(count(&pdf, b"/Luminosity"), 0, "no graphics-state luminosity mask");
}

/// Guard: an opaque cropped photo still becomes a JPEG.
#[test]
fn cropped_opaque_photo_is_a_jpeg() {
    let pdf = pdf_of(png(false), [0.0, 0.25, 0.25, 0.25]);
    assert_eq!(count(&pdf, b"/DCTDecode"), 1, "opaque photo cut: a JPEG");
    assert_eq!(count(&pdf, b"/SMask"), 0, "opaque: no soft mask");
}
