//! PDF export keeps Windows metafile pictures (WMF/EMF) as vector drawing, as PowerPoint's Export to
//! PDF does: shapes become PDF paths and a bitmap the metafile carries is embedded once at its own
//! pixel size, instead of the whole picture being rasterized.

use std::sync::Arc;

use deckcraft_model::style::PictureFill;
use deckcraft_model::{Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use deckcraft_pdf::{PageLayout, PdfOptions, export};
use hayro_syntax::object::{Dict, Number, Stream};

/// A placeable WMF, 2880 x 1440 twips at 1440 per inch, with `records` (function, 16-bit params).
fn wmf(records: &[(u16, Vec<u8>)]) -> Vec<u8> {
    let mut body = Vec::new();
    for (func, params) in records {
        let mut p = params.clone();
        if p.len() % 2 == 1 {
            p.push(0);
        }
        body.extend(((6 + p.len()) as u32 / 2).to_le_bytes());
        body.extend(func.to_le_bytes());
        body.extend(p);
    }
    body.extend([3, 0, 0, 0, 0, 0]);
    let mut f = 0x9AC6_CDD7u32.to_le_bytes().to_vec();
    f.extend(0u16.to_le_bytes());
    for v in [0i16, 0, 2880, 1440] {
        f.extend(v.to_le_bytes());
    }
    f.extend(1440u16.to_le_bytes());
    f.extend(0u32.to_le_bytes());
    f.extend(0u16.to_le_bytes());
    let total = (f.len() + 18 + body.len()) / 2;
    for v in [1u16, 9, 0x300] {
        f.extend(v.to_le_bytes());
    }
    f.extend((total as u32).to_le_bytes());
    f.extend(16u16.to_le_bytes());
    f.extend(0u32.to_le_bytes());
    f.extend(0u16.to_le_bytes());
    f.extend(body);
    f
}

fn i16s(v: &[i32]) -> Vec<u8> {
    v.iter().flat_map(|x| (*x as i16).to_le_bytes()).collect()
}

/// CREATEBRUSHINDIRECT (solid red), SELECTOBJECT 0, RECTANGLE (bottom, right, top, left).
fn red_rectangle() -> Vec<u8> {
    wmf(&[(0x02FC, i16s(&[0, 0xFF, 0, 0])), (0x012D, i16s(&[0])), (0x041B, i16s(&[1440, 2880, 0, 0]))])
}

/// One STRETCHDIB of a 4 x 2, 24-bit DIB stretched over the whole picture.
fn bitmap_4x2() -> Vec<u8> {
    let mut p = 0x00CC_0020u32.to_le_bytes().to_vec(); // SRCCOPY
    // colour usage, srcH, srcW, ySrc, xSrc, destH, destW, yDest, xDest
    p.extend(i16s(&[0, 2, 4, 0, 0, 1440, 2880, 0, 0]));
    // BITMAPINFOHEADER
    p.extend(40u32.to_le_bytes());
    p.extend(4i32.to_le_bytes());
    p.extend(2i32.to_le_bytes());
    p.extend(1u16.to_le_bytes());
    p.extend(24u16.to_le_bytes());
    p.extend([0u8; 24]);
    // Two bottom-up rows of 4 BGR pixels (12 bytes, already 4-byte aligned).
    for row in [[0u8, 0, 255], [255, 0, 0]] {
        for _ in 0..4 {
            p.extend(row);
        }
    }
    wmf(&[(0x0F43, p)])
}

fn deck(picture: Vec<u8>) -> Presentation {
    let mut p = Presentation::default();
    let media = p.add_media("image1.wmf", "image/x-wmf", picture).expect("media");
    let fill = PictureFill { media, ..Default::default() };
    let sh = Shape { id: ShapeId(600), xfrm: Some(Xfrm::new(100.0, 100.0, 400.0, 200.0)), kind: ShapeKind::Picture { fill }, ..Default::default() };
    Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    p
}

/// (width, height) of every image XObject the first page draws.
fn page_images(bytes: &[u8]) -> Vec<(u32, u32)> {
    let pdf = hayro_syntax::Pdf::new(bytes.to_vec()).expect("pdf");
    let page = &pdf.pages()[0];
    let Some(resources) = page.raw().get::<Dict<'_>>(b"Resources") else { return Vec::new() };
    let Some(xobjects) = resources.get::<Dict<'_>>(b"XObject") else { return Vec::new() };
    let mut out = Vec::new();
    for key in xobjects.keys() {
        let Some(stream) = xobjects.get::<Stream<'_>>(key) else { continue };
        let dict = stream.dict();
        if dict.get::<hayro_syntax::object::Name<'_>>(b"Subtype").is_some_and(|n| n.as_ref() == b"Image") {
            let num = |k: &[u8]| dict.get::<Number>(k).map(|n| n.as_f64() as u32).unwrap_or(0);
            out.push((num(b"Width"), num(b"Height")));
        }
    }
    out
}

fn opts() -> PdfOptions {
    PdfOptions { layout: PageLayout::Slides, dpi: 72.0, ..Default::default() }
}

#[test]
fn a_wmf_rectangle_exports_as_a_path_not_an_image() {
    let pdf = export(&deck(red_rectangle()), &opts()).expect("export");
    let images = page_images(&pdf);
    assert!(images.is_empty(), "a metafile's rectangle must be a PDF path, not a raster: {images:?}");
}

#[test]
fn a_bitmap_in_a_wmf_is_embedded_at_its_own_size() {
    let pdf = export(&deck(bitmap_4x2()), &opts()).expect("export");
    assert_eq!(page_images(&pdf), vec![(4, 2)], "the DIB is embedded once at its own 4 x 2 pixels");
}
