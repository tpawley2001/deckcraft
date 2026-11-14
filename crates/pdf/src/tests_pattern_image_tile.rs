//! Vector PDF export of two-colour pattern fills (`a:pattFill`, ECMA-376 Part 1 §20.1.8.47): a tiling
//! pattern (ISO 32000-1 §8.7.3) whose tile paints one 16 x 16 image with doubled cells, as PowerPoint's PDF
//! export does, so viewers average the cells at low zoom instead of drawing them darker cell by cell.

use std::sync::Arc;

use super::*;
use deckcraft_color::Rgba;
use deckcraft_model::style::{ColorRef, Fill as ShapeFill, PatternFill};
use deckcraft_model::{Shape, ShapeId, Xfrm};
use hayro_syntax::object::{Dict, Number, Stream};

fn pdf_of(preset: &str, fg: Rgba, bg: Rgba) -> Vec<u8> {
    let mut p = deckcraft_model::defaults::new_presentation(None);
    let s = Arc::make_mut(&mut p.slides[0]);
    s.shapes.clear();
    let fill = ShapeFill::Pattern(PatternFill { preset: preset.into(), fg: ColorRef::rgb(fg), bg: ColorRef::rgb(bg) });
    s.shapes.push(Shape { id: ShapeId(900), xfrm: Some(Xfrm::new(100.0, 100.0, 300.0, 200.0)), fill: Some(fill), ..Default::default() });
    let o = PdfOptions { layout: PageLayout::Slides, dpi: 72.0, ..Default::default() };
    export_with(&p, &o, false).expect("export")
}

/// Each tiling pattern on page 1: its images as (size, decoded RGB, decoded SMask).
type Img = ((u32, u32), Vec<u8>, Option<Vec<u8>>);
fn pattern_images(bytes: Vec<u8>) -> Vec<Vec<Img>> {
    let pdf = hayro_syntax::Pdf::new(bytes).expect("pdf");
    let page = &pdf.pages()[0];
    let resources = page.raw().get::<Dict>(b"Resources").expect("resources");
    let Some(patterns) = resources.get::<Dict>(b"Pattern") else { return vec![] };
    let mut out = vec![];
    for key in patterns.keys() {
        let Some(pat) = patterns.get::<Stream>(key) else { continue };
        let mut imgs = vec![];
        if let Some(xo) = pat.dict().get::<Dict>(b"Resources").and_then(|r| r.get::<Dict>(b"XObject")) {
            for k in xo.keys() {
                let s = xo.get::<Stream>(k).expect("xobject");
                let d = s.dict();
                let size = (d.get::<Number>(b"Width").map_or(0, |n| n.as_f64() as u32), d.get::<Number>(b"Height").map_or(0, |n| n.as_f64() as u32));
                let alpha = d.get::<Stream>(b"SMask").map(|m| m.decoded().expect("smask").into_owned());
                imgs.push((size, s.decoded().expect("decoded").into_owned(), alpha));
            }
        }
        out.push(imgs);
    }
    out
}

fn one_tile(preset: &str, fg: Rgba, bg: Rgba) -> Img {
    let pats = pattern_images(pdf_of(preset, fg, bg));
    assert_eq!(pats.len(), 1, "one tiling pattern for the fill");
    let imgs = &pats[0];
    assert_eq!(imgs.len(), 1, "the tile paints exactly one image, got {}", imgs.len());
    imgs[0].clone()
}

#[test]
fn opaque_pattern_tile_is_one_16x16_image_of_the_cells() {
    // dkUpDiag: not symmetric top to bottom, so a mirrored image fails.
    for preset in ["pct50", "dkUpDiag", "horzBrick", "ltHorz"] {
        let fg = Rgba::rgb(0x20, 0x40, 0x60);
        let bg = Rgba::rgb(0xF0, 0xE0, 0xD0);
        let (size, rgb, alpha) = one_tile(preset, fg, bg);
        assert_eq!(size, (16, 16), "{preset}");
        assert!(alpha.is_none(), "{preset}: both colours opaque -> no soft mask");
        assert_eq!(rgb.len(), 16 * 16 * 3, "{preset}: DeviceRGB 8 bpc");
        let bits = deckcraft_render::pattern_tile(preset);
        for y in 0..16 {
            for x in 0..16 {
                let want = if deckcraft_render::pattern_is_fg(&bits, x / 2, y / 2) { fg } else { bg };
                let i = (y * 16 + x) * 3;
                assert_eq!(&rgb[i..i + 3], &[want.r, want.g, want.b], "{preset}: pixel ({x}, {y})");
            }
        }
    }
}

#[test]
fn pattern_tile_has_no_vector_cells() {
    // The page itself keeps no 8 x 8 picture of the area: the only images are the tile's.
    let pdf = pdf_of("pct50", Rgba::BLACK, Rgba::WHITE);
    assert!(pdf.windows(14).any(|w| w == b"/PatternType 1"), "still a tiling pattern");
    assert!(pdf.windows(9).any(|w| w == b"/XStep 16") && pdf.windows(9).any(|w| w == b"/YStep 16"), "16 x 16 doubled cell tile");
    let (size, ..) = one_tile("pct50", Rgba::BLACK, Rgba::WHITE);
    assert_eq!(size, (16, 16));
}

#[test]
fn translucent_foreground_gets_a_soft_mask() {
    let fg = Rgba::rgba(0, 0, 0, 128);
    let bg = Rgba::rgba(0xFF, 0xFF, 0xFF, 0);
    let (size, _rgb, alpha) = one_tile("pct25", fg, bg);
    assert_eq!(size, (16, 16));
    let alpha = alpha.expect("a translucent colour needs an SMask");
    assert_eq!(alpha.len(), 256, "16 x 16 DeviceGray mask");
    let bits = deckcraft_render::pattern_tile("pct25");
    for y in 0..16 {
        for x in 0..16 {
            let want = if deckcraft_render::pattern_is_fg(&bits, x / 2, y / 2) { 128 } else { 0 };
            assert_eq!(alpha[y * 16 + x], want, "alpha at ({x}, {y})");
        }
    }
}

#[test]
fn uniform_pattern_stays_a_solid_fill() {
    let pdf = pdf_of("pct50", Rgba::rgb(9, 9, 9), Rgba::rgb(9, 9, 9));
    assert!(!pdf.windows(14).any(|w| w == b"/PatternType 1"));
}
