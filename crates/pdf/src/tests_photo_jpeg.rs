//! Vector PDF export embeds an opaque photographic (more than 256 colours) PNG picture as a JPEG,
//! like PowerPoint's Export to PDF; a translucent one and few-colour pictures stay lossless.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use super::*;
use deckcraft_model::style::PictureFill;
use deckcraft_model::{Shape, ShapeId, ShapeKind, Xfrm};

/// A 400 x 300 RGBA PNG. `photo`: noisy gradient (thousands of colours); else 4 flat colours.
fn png(photo: bool, alpha: u8) -> Vec<u8> {
    let (w, h) = (400u32, 300u32);
    let mut seed = 12345u32;
    let px: Vec<u8> = (0..w * h)
        .flat_map(|i| {
            let (x, y) = (i % w, i / w);
            if photo {
                seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
                let n = (seed >> 16) as u8 % 24;
                [(x * 255 / w) as u8 ^ n, (y * 255 / h) as u8 ^ n, ((x + y) % 256) as u8, alpha]
            } else {
                let c = if x < w / 2 {
                    if y < h / 2 { 0 } else { 80 }
                } else if y < h / 2 {
                    160
                } else {
                    240
                };
                [c, 255 - c, 40, alpha]
            }
        })
        .collect();
    deckcraft_render::Image { width: w, height: h, pixels: px }.to_png()
}

fn pdf_of(data: Vec<u8>) -> Vec<u8> {
    let mut p = deckcraft_model::defaults::new_presentation(None);
    let media = p.add_media("picture.png", "image/png", data).expect("media");
    let s = Arc::make_mut(&mut p.slides[0]);
    s.shapes.clear();
    s.shapes.push(Shape {
        id: ShapeId(901),
        xfrm: Some(Xfrm::new(100.0, 100.0, 400.0, 300.0)),
        kind: ShapeKind::Picture { fill: PictureFill { media, ..Default::default() } },
        ..Default::default()
    });
    let o = PdfOptions { layout: PageLayout::Slides, dpi: 72.0, ..Default::default() };
    export_with(&p, &o, false).expect("export")
}

fn count(hay: &[u8], needle: &[u8]) -> usize {
    hay.windows(needle.len()).filter(|w| *w == needle).count()
}

#[test]
fn opaque_photo_png_embeds_as_jpeg_without_smask() {
    let src = png(true, 255);
    let pdf = pdf_of(src.clone());
    assert_eq!(count(&pdf, b"/DCTDecode"), 1, "the photo is a JPEG");
    assert_eq!(count(&pdf, b"/SMask"), 0, "opaque: no soft mask");
    assert!(pdf.len() < src.len() / 2, "pdf {} bytes vs png {}", pdf.len(), src.len());
}

#[test]
fn translucent_photo_png_stays_lossless_with_image_smask() {
    let pdf = pdf_of(png(true, 128));
    assert_eq!(count(&pdf, b"/DCTDecode"), 0, "translucent: never a JPEG");
    assert_eq!(count(&pdf, b"/SMask"), 1, "alpha kept as the image's soft mask");
    assert_eq!(count(&pdf, b"/Luminosity"), 0, "no graphics-state luminosity mask");
}

#[test]
fn few_colour_png_stays_lossless() {
    let pdf = pdf_of(png(false, 255));
    assert_eq!(count(&pdf, b"/DCTDecode"), 0, "4 colours: never a JPEG");
    assert_eq!(count(&pdf, b"/Subtype/Image"), 1, "one picture");
}
