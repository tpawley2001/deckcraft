//! Preset tiles retain their page period while doubling image samples in both axes.
use super::*;
use deckcraft_color::Rgba;
use deckcraft_model::style::{ColorRef, Fill, PatternFill};
use deckcraft_model::{Shape, ShapeId, Xfrm};
use hayro_syntax::object::{Array, Dict, Number, Stream};
use std::sync::Arc;

#[test]
fn doubled_tile_geometry_pixels_and_soft_mask() {
    for alpha in [255, 128] {
        let mut deck = deckcraft_model::defaults::new_presentation(None);
        let width = 300.0;
        let height = 200.0;
        let fg = Rgba::rgba(32, 64, 96, alpha);
        let bg = Rgba::WHITE;
        let slide = Arc::make_mut(&mut deck.slides[0]);
        slide.shapes.clear();
        slide.shapes.push(Shape {
            id: ShapeId(900),
            xfrm: Some(Xfrm::new(100.0, 100.0, width, height)),
            fill: Some(Fill::Pattern(PatternFill { preset: "ltHorz".into(), fg: ColorRef::rgb(fg), bg: ColorRef::rgb(bg) })),
            ..Default::default()
        });
        let bytes = export_with(&deck, &PdfOptions { vector: true, dpi: 72.0, ..Default::default() }, false).expect("export");
        let pdf = hayro_syntax::Pdf::new(bytes).expect("PDF");
        let resources = pdf.pages()[0].raw().get::<Dict>(b"Resources").expect("resources");
        let patterns = resources.get::<Dict>(b"Pattern").expect("patterns");
        assert_eq!(patterns.keys().count(), 1);
        let pattern = patterns.get::<Stream>(patterns.keys().next().expect("pattern key")).expect("pattern");
        let dict = pattern.dict();
        let numbers = |key: &[u8]| dict.get::<Array>(key).expect("array").iter::<Number>().map(|n| n.as_f64()).collect::<Vec<_>>();
        assert_eq!(numbers(b"BBox"), vec![0.0, 0.0, 16.0, 16.0]);
        let matrix = numbers(b"Matrix");
        for (step, scale, extent) in [(b"XStep", matrix[0], width), (b"YStep", matrix[3].abs(), height)] {
            let step = dict.get::<Number>(step).expect("step").as_f64();
            assert_eq!(step, 16.0);
            // At 1:1 slide size, extent / 0.75 cells span the shape.
            let old_scale = extent / (extent / 0.75);
            assert!((step * scale - 8.0 * old_scale).abs() < 1e-6);
        }
        let objects = dict.get::<Dict>(b"Resources").expect("tile resources").get::<Dict>(b"XObject").expect("images");
        assert_eq!(objects.keys().count(), 1);
        let image = objects.get::<Stream>(objects.keys().next().expect("image key")).expect("image");
        let size = |s: &Stream<'_>| {
            for key in [b"Width".as_slice(), b"Height".as_slice()] {
                assert_eq!(s.dict().get::<Number>(key).expect("dimension").as_f64(), 16.0);
            }
        };
        size(&image);
        assert!(!image.dict().get::<bool>(b"Interpolate").unwrap_or(false));
        let rgb = image.decoded().expect("pixels");
        assert_eq!(rgb.len(), 16 * 16 * 3);
        let mask = image.dict().get::<Stream>(b"SMask");
        assert_eq!(mask.is_some(), alpha != 255);
        let mask_pixels = mask.as_ref().map(|m| {
            size(m);
            m.decoded().expect("mask").into_owned()
        });
        let bits = deckcraft_render::pattern_tile("ltHorz");
        for y in 0..16 {
            for x in 0..16 {
                let c = if deckcraft_render::pattern_is_fg(&bits, x / 2, y / 2) { fg } else { bg };
                let i = y * 16 + x;
                assert_eq!(&rgb[i * 3..i * 3 + 3], &[c.r, c.g, c.b]);
                if let Some(mask) = &mask_pixels {
                    assert_eq!(mask.len(), 256);
                    assert_eq!(mask[i], c.a);
                }
            }
        }
    }
}
