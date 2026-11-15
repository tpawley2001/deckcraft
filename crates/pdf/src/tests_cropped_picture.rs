//! Vector PDF export embeds a cropped non-JPEG picture already cut to its crop (ECMA-376 Part 1
//! §20.1.8.55 `srcRect`), drawn at the cropped bounds, as PowerPoint's Export to PDF does; JPEGs
//! stay byte for byte (see `jpeg_pictures_are_embedded_as_they_are`).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use super::*;
use deckcraft_model::style::PictureFill;
use deckcraft_model::{Shape, ShapeId, ShapeKind, Xfrm};

/// A 64 x 48 PNG whose red channel encodes x (x * 4) and green y (y * 5).
fn png() -> Vec<u8> {
    let px: Vec<u8> = (0..64 * 48).flat_map(|i| [(i % 64 * 4) as u8, (i / 64 * 5) as u8, 128, 255]).collect();
    deckcraft_render::Image { width: 64, height: 48, pixels: px }.to_png()
}

fn pic(id: u32, media: deckcraft_model::MediaId, crop: [f64; 4]) -> Shape {
    Shape {
        id: ShapeId(id),
        xfrm: Some(Xfrm::new(100.0, 100.0, 320.0, 240.0)),
        kind: ShapeKind::Picture { fill: PictureFill { media, crop, ..Default::default() } },
        ..Default::default()
    }
}

/// Vector PDF of a blank slide holding one picture per crop, all sharing one PNG.
fn pdf_of(crops: &[[f64; 4]]) -> Vec<u8> {
    let mut p = deckcraft_model::defaults::new_presentation(None);
    let media = p.add_media("shot.png", "image/png", png()).expect("media");
    let s = Arc::make_mut(&mut p.slides[0]);
    s.shapes.clear();
    for (i, c) in crops.iter().enumerate() {
        s.shapes.push(pic(900 + i as u32, media, *c));
    }
    let o = PdfOptions { layout: PageLayout::Slides, dpi: 72.0, ..Default::default() };
    export_with(&p, &o, false).expect("export")
}

/// (width, height) of every image XObject.
fn images(pdf: &[u8]) -> Vec<(u32, u32)> {
    let num = |d: &[u8], key: &[u8]| -> u32 {
        let Some(at) = d.windows(key.len()).position(|w| w == key) else { return 0 };
        d[at + key.len()..]
            .iter()
            .skip_while(|c| c.is_ascii_whitespace())
            .take_while(|c| c.is_ascii_digit())
            .fold(0, |n, c| n * 10 + u32::from(c - b'0'))
    };
    let key = b"/Subtype/Image";
    let mut out = vec![];
    for (at, _) in pdf.windows(key.len()).enumerate().filter(|(_, w)| *w == key) {
        let start = pdf[..at].windows(3).rposition(|w| w == b"obj").unwrap_or(0);
        let end = at + pdf[at..].windows(6).position(|w| w == b"stream").unwrap_or(0);
        let d = &pdf[start..end];
        out.push((num(d, b"/Width"), num(d, b"/Height")));
    }
    out.sort_unstable();
    out
}

#[test]
fn a_cropped_png_embeds_only_its_cropped_pixels() {
    // 16 px off the left, 6 px off the bottom.
    assert_eq!(images(&pdf_of(&[[0.25, 0.0, 0.0, 0.125]])), vec![(48, 42)]);
}

#[test]
fn top_and_right_crops_cut_too() {
    // 24 px off the top, 16 px off the right.
    assert_eq!(images(&pdf_of(&[[0.0, 0.5, 0.25, 0.0]])), vec![(48, 24)]);
}

#[test]
fn one_png_with_two_crops_embeds_two_cut_images() {
    assert_eq!(images(&pdf_of(&[[0.25, 0.0, 0.0, 0.125], [0.0, 0.5, 0.25, 0.0]])), vec![(48, 24), (48, 42)]);
}

/// Guard: an uncropped PNG is embedded whole, once.
#[test]
fn an_uncropped_png_is_embedded_whole() {
    assert_eq!(images(&pdf_of(&[[0.0; 4]])), vec![(64, 48)]);
}

/// Guard: padding (a negative crop) cuts nothing.
#[test]
fn a_padding_crop_keeps_the_whole_png() {
    assert_eq!(images(&pdf_of(&[[-0.1, 0.0, 0.0, 0.0]])), vec![(64, 48)]);
}

/// Guard: a crop that leaves nothing (left + right > 1) or isn't a number falls back without a panic.
#[test]
fn an_empty_or_invalid_crop_falls_back_to_the_whole_png() {
    assert_eq!(images(&pdf_of(&[[0.6, 0.0, 0.6, 0.0]])), vec![(64, 48)]);
    assert_eq!(images(&pdf_of(&[[f64::NAN, 0.0, 0.0, 0.0]])), vec![(64, 48)]);
}
