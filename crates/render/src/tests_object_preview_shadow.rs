//! An embedded object's preview (`ShapeKind::Opaque` with a preview picture) casts its shape's outer
//! shadow from the preview's pixels, as a picture does and as PowerPoint draws it (P02-406).
#![allow(clippy::unwrap_used)]

use super::{RenderOpts, render_slide};
use deckcraft_model::style::{Effects, PictureFill, Shadow};
use deckcraft_model::{ColorRef, Presentation, Rgba, Shape, ShapeId, ShapeKind, Xfrm};

fn png(w: u32, h: u32, rgb: [u8; 3]) -> Vec<u8> {
    let mut out = std::io::Cursor::new(vec![]);
    image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(w, h, image::Rgb(rgb))).write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}

/// Grey #808080, 6 pt right and 6 pt down, no blur.
fn shadow() -> Effects {
    Effects {
        outer_shadow: Some(Shadow {
            color: ColorRef::rgb(Rgba::rgb(128, 128, 128)),
            blur: 0.0,
            dist: 6.0 * std::f64::consts::SQRT_2,
            dir: 45.0,
            inner: false,
            sx: 1.0,
            sy: 1.0,
            kx: 0.0,
            ky: 0.0,
            align: String::new(),
            rotate_with_shape: false,
        }),
        ..Default::default()
    }
}

/// A 400 x 200 pt shape at (100, 100) showing an opaque red preview, as an object or a picture.
fn render(object: bool) -> crate::raster::Image {
    let mut p = Presentation::default();
    let media = p.add_media("preview.png", "image/png", png(40, 20, [255, 0, 0])).unwrap();
    let kind = if object {
        ShapeKind::Opaque { xml: String::new(), preview: Some(media), label: "Excel.Chart.8".into(), parts: vec![], external: vec![] }
    } else {
        ShapeKind::Picture { fill: PictureFill { media, ..Default::default() } }
    };
    let sh = Shape { id: ShapeId(640), xfrm: Some(Xfrm::new(100.0, 100.0, 400.0, 200.0)), kind, effects: Some(shadow()), ..Default::default() };
    std::sync::Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    render_slide(&p, 0, &RenderOpts { scale: 1.0, ..Default::default() })
}

fn is_shadow(px: [u8; 4]) -> bool {
    px[..3].iter().all(|&c| c.abs_diff(128) <= 12)
}

#[test]
fn object_preview_casts_its_shadow() {
    let img = render(true);
    for (x, y) in [(503, 250), (300, 303)] {
        let px = img.pixel(x, y);
        assert!(is_shadow(px), "shadow grey at ({x}, {y}), got {px:?}");
    }
}

#[test]
fn object_shadow_starts_at_the_offset() {
    let img = render(true);
    let px = img.pixel(503, 103);
    assert!(px[..3].iter().all(|&c| c > 240), "white above the shadow's top edge, got {px:?}");
}

/// Control: a picture already casts it.
#[test]
fn picture_casts_the_same_shadow() {
    let img = render(false);
    for (x, y) in [(503, 250), (300, 303)] {
        let px = img.pixel(x, y);
        assert!(is_shadow(px), "shadow grey at ({x}, {y}), got {px:?}");
    }
}
