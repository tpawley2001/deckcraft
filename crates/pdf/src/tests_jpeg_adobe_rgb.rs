//! Vector PDF export keeps a 3-component JPEG whose Adobe APP14 marker says transform 0 (RGB
//! components, no YCbCr conversion) as a 3-component image: it must never be written as
//! `/DeviceCMYK` (viewers then draw it grey, as squashed side-by-side copies). Other JPEGs stay
//! embedded byte for byte.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use super::*;
use deckcraft_model::style::PictureFill;
use deckcraft_model::{Shape, ShapeId, ShapeKind, Xfrm};

/// A 64 x 48 baseline JPEG (3 components, JFIF).
fn jpeg() -> Vec<u8> {
    let px: Vec<u8> = (0..64 * 48).flat_map(|i| [(i % 64 * 4) as u8, (i / 64 * 5) as u8, 128, 255]).collect();
    deckcraft_render::Image { width: 64, height: 48, pixels: px }.to_jpeg(90)
}

/// `jpeg()` with an Adobe APP14 segment (version 100, flags 0, given transform) right after SOI.
fn with_adobe(transform: u8) -> Vec<u8> {
    let j = jpeg();
    let mut out = j[..2].to_vec();
    out.extend_from_slice(&[0xFF, 0xEE, 0x00, 0x0E]);
    out.extend_from_slice(b"Adobe");
    out.extend_from_slice(&[0x00, 0x64, 0x00, 0x00, 0x00, 0x00, transform]);
    out.extend_from_slice(&j[2..]);
    out
}

fn pdf_of(data: Vec<u8>) -> Vec<u8> {
    let mut p = deckcraft_model::defaults::new_presentation(None);
    let media = p.add_media("photo.jpg", "image/jpeg", data).expect("media");
    let s = Arc::make_mut(&mut p.slides[0]);
    s.shapes.clear();
    s.shapes.push(Shape {
        id: ShapeId(900),
        xfrm: Some(Xfrm::new(100.0, 100.0, 320.0, 240.0)),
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
fn adobe_transform0_rgb_jpeg_is_not_cmyk() {
    let pdf = pdf_of(with_adobe(0));
    assert_eq!(count(&pdf, b"/Subtype/Image"), 1, "one picture");
    assert_eq!(count(&pdf, b"/DeviceCMYK"), 0, "a 3-component transform-0 JPEG must not be written as CMYK");
}

#[test]
fn adobe_transform1_jpeg_stays_byte_for_byte() {
    let data = with_adobe(1);
    let pdf = pdf_of(data.clone());
    assert_eq!(count(&pdf, b"/DCTDecode"), 1);
    assert_eq!(count(&pdf, &data[..64]), 1, "embedded as it is");
    assert_eq!(count(&pdf, b"/DeviceCMYK"), 0);
}

#[test]
fn plain_jpeg_stays_byte_for_byte() {
    let data = jpeg();
    let pdf = pdf_of(data.clone());
    assert_eq!(count(&pdf, b"/DCTDecode"), 1);
    assert_eq!(count(&pdf, &data[..64]), 1, "embedded as it is");
    assert_eq!(count(&pdf, b"/DeviceCMYK"), 0);
}
