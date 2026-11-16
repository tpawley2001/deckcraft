//! More of a metafile picture's records kept as vector drawing in PDF export: clip regions, text,
//! even-odd polygons; a recoloured metafile still goes through pixels.

use std::collections::HashMap;
use std::sync::Arc;

use deckcraft_model::style::{PictureAdjust, PictureFill};
use deckcraft_model::{Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use deckcraft_pdf::{PageLayout, PdfOptions, export};
use hayro_syntax::content::ops::TypedInstruction;
use hayro_syntax::object::{Dict, Number, Object, Stream};

/// A placeable WMF, 2880 x 1440 twips at 1440 per inch, with `records` (function, params).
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

/// CREATEBRUSHINDIRECT (solid red) and SELECTOBJECT 0.
fn red_brush() -> Vec<(u16, Vec<u8>)> {
    vec![(0x02FC, i16s(&[0, 0xFF, 0, 0])), (0x012D, i16s(&[0]))]
}

fn red_rectangle(clip: bool) -> Vec<u8> {
    let mut recs = red_brush();
    if clip {
        // EXCLUDECLIPRECT (bottom, right, top, left) of the right half leaves the left half.
        // (INTERSECTCLIPRECT is not applied in WMF, matching PowerPoint.)
        recs.push((0x0415, i16s(&[1440, 2880, 0, 1440])));
    }
    recs.push((0x041B, i16s(&[1440, 2880, 0, 0])));
    wmf(&recs)
}

/// SETPOLYFILLMODE alternate, then a POLYPOLYGON of a square with a square hole.
fn square_with_hole() -> Vec<u8> {
    let mut recs = red_brush();
    recs.push((0x0106, i16s(&[1])));
    let mut p = i16s(&[2, 4, 4]);
    p.extend(i16s(&[0, 0, 1400, 0, 1400, 1400, 0, 1400]));
    p.extend(i16s(&[400, 400, 1000, 400, 1000, 1000, 400, 1000]));
    recs.push((0x0538, p));
    wmf(&recs)
}

/// TEXTOUT "Hello" at (100, 700).
fn hello() -> Vec<u8> {
    let mut p = i16s(&[5]);
    p.extend(b"Hello\0");
    p.extend(i16s(&[700, 100]));
    wmf(&[(0x0521, p)])
}

fn deck(picture: Vec<u8>, adjust: PictureAdjust) -> Presentation {
    let mut p = Presentation::default();
    let media = p.add_media("image1.wmf", "image/x-wmf", picture).expect("media");
    let fill = PictureFill { media, adjust, ..Default::default() };
    let sh = Shape { id: ShapeId(600), xfrm: Some(Xfrm::new(100.0, 100.0, 400.0, 200.0)), kind: ShapeKind::Picture { fill }, ..Default::default() };
    Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    p
}

fn export_of(picture: Vec<u8>, adjust: PictureAdjust) -> Vec<u8> {
    export(&deck(picture, adjust), &PdfOptions { layout: PageLayout::Slides, dpi: 72.0, ..Default::default() }).expect("export")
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

/// How many clip (`W`, `W*`) and even-odd fill (`f*`) operators the first page has.
fn clips_and_even_odd_fills(bytes: &[u8]) -> (usize, usize) {
    let pdf = hayro_syntax::Pdf::new(bytes.to_vec()).expect("pdf");
    let page = &pdf.pages()[0];
    let (mut clips, mut eo) = (0, 0);
    let mut ops = page.typed_operations();
    while let Some(op) = ops.next() {
        match op {
            TypedInstruction::ClipNonZero(_) | TypedInstruction::ClipEvenOdd(_) => clips += 1,
            TypedInstruction::FillPathEvenOdd(_) | TypedInstruction::FillAndStrokeEvenOdd(_) => eo += 1,
            _ => {}
        }
    }
    (clips, eo)
}

/// The text the first page shows, decoded through each font's ToUnicode map (two-byte CIDs).
fn page_text(bytes: &[u8]) -> String {
    let pdf = hayro_syntax::Pdf::new(bytes.to_vec()).expect("pdf");
    let page = &pdf.pages()[0];
    let resources = page.raw().get::<Dict<'_>>(b"Resources").expect("resources");
    let Some(fonts) = resources.get::<Dict<'_>>(b"Font") else { return String::new() };
    let mut mapping = HashMap::<u16, String>::new();
    for key in fonts.keys() {
        let font = fonts.get::<Dict<'_>>(key).expect("font");
        let Some(cmap) = font.get::<Stream<'_>>(b"ToUnicode") else { continue };
        let cmap = cmap.decoded().expect("cmap").into_owned();
        let cmap = String::from_utf8_lossy(&cmap).into_owned();
        let mut in_map = false;
        for line in cmap.lines() {
            if line.ends_with("beginbfchar") {
                in_map = true;
            } else if line == "endbfchar" {
                in_map = false;
            } else if in_map {
                let parts: Vec<_> = line.split_whitespace().collect();
                let (Some(cid), Some(value)) = (parts.first(), parts.get(1)) else { continue };
                let Ok(cid) = u16::from_str_radix(cid.trim_matches(['<', '>']), 16) else { continue };
                let units: Vec<u16> = value
                    .trim_matches(['<', '>'])
                    .as_bytes()
                    .chunks(4)
                    .filter_map(|c| u16::from_str_radix(std::str::from_utf8(c).ok()?, 16).ok())
                    .collect();
                mapping.entry(cid).or_insert_with(|| String::from_utf16_lossy(&units));
            }
        }
    }
    let mut text = String::new();
    let mut append = |b: &[u8]| {
        for pair in b.chunks(2).filter(|c| c.len() == 2) {
            if let Some(s) = mapping.get(&u16::from_be_bytes([pair[0], pair[1]])) {
                text.push_str(s);
            }
        }
    };
    let mut ops = page.typed_operations();
    while let Some(op) = ops.next() {
        match op {
            TypedInstruction::ShowText(v) => append(v.0.as_bytes()),
            TypedInstruction::ShowTexts(v) => {
                for o in v.0.iter::<Object<'_>>() {
                    if let Object::String(s) = o {
                        append(s.as_bytes());
                    }
                }
            }
            _ => {}
        }
    }
    text
}

#[test]
fn a_wmf_clip_region_is_a_pdf_clip() {
    let plain = export_of(red_rectangle(false), PictureAdjust::default());
    let clipped = export_of(red_rectangle(true), PictureAdjust::default());
    assert!(page_images(&clipped).is_empty(), "a clipped rectangle stays a path");
    let (before, _) = clips_and_even_odd_fills(&plain);
    let (after, _) = clips_and_even_odd_fills(&clipped);
    assert!(after > before, "the clip rectangle adds a clip path ({before} -> {after})");
}

#[test]
fn wmf_text_exports_as_text() {
    let pdf = export_of(hello(), PictureAdjust::default());
    assert!(page_images(&pdf).is_empty(), "text is not rasterized");
    assert!(page_text(&pdf).contains("Hello"), "the string is on the page as text: {:?}", page_text(&pdf));
}

#[test]
fn an_alternate_fill_polygon_is_an_even_odd_path() {
    let pdf = export_of(square_with_hole(), PictureAdjust::default());
    assert!(page_images(&pdf).is_empty());
    let (_, eo) = clips_and_even_odd_fills(&pdf);
    assert!(eo >= 1, "the hole is kept by an even-odd fill");
}

#[test]
fn a_recoloured_wmf_still_exports_as_pixels() {
    let pdf = export_of(red_rectangle(false), PictureAdjust { grayscale: true, ..Default::default() });
    assert!(!page_images(&pdf).is_empty(), "grayscale goes through the raster path");
}
