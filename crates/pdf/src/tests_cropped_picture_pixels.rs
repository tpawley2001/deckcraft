//! The pixels a cropped picture is cut to in vector PDF export are the crop's own: the first
//! embedded pixel is the source pixel at the crop's top-left corner.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use deckcraft_render::canvas::CanvasImage;

/// A 64 x 48 PNG whose red channel encodes x (x * 4) and green y (y * 5).
fn png() -> Arc<Vec<u8>> {
    let px: Vec<u8> = (0..64 * 48).flat_map(|i| [(i % 64 * 4) as u8, (i / 64 * 5) as u8, 128, 255]).collect();
    Arc::new(deckcraft_render::Image { width: 64, height: 48, pixels: px }.to_png())
}

fn first_px(cut: [u32; 4]) -> (u32, u32, [u8; 2]) {
    let data = png();
    let img = CanvasImage { width: 64.0, height: 48.0, pixmap: None, encoded: Some(&data) };
    let (px, w, h) = crate::vector::cut_rgba(&img, cut).expect("cut");
    (w, h, [px[0], px[1]])
}

#[test]
fn the_cut_starts_at_the_crops_corner() {
    assert_eq!(first_px([16, 0, 64, 42]), (48, 42, [16 * 4, 0]));
    assert_eq!(first_px([0, 24, 48, 48]), (48, 24, [0, 24 * 5]));
}

/// Guard: a rectangle outside the picture is not cut (no panic, no allocation).
#[test]
fn a_cut_outside_the_picture_is_refused() {
    let data = png();
    let img = CanvasImage { width: 64.0, height: 48.0, pixmap: None, encoded: Some(&data) };
    assert!(crate::vector::cut_rgba(&img, [0, 0, 65, 48]).is_none());
    assert!(crate::vector::cut_rgba(&img, [10, 0, 10, 48]).is_none());
    assert!(crate::vector::cut_rgba(&img, [0, 0, u32::MAX, u32::MAX]).is_none());
}
