//! PDF export draws slides as vector artwork by default (like PowerPoint's Export to PDF): shapes
//! become PDF paths, text is real text, and a slide is not one page-sized raster image.

use std::collections::HashMap;
use std::sync::Arc;

use deckcraft_model::style::{ColorRef, Fill, Gradient, GradientShape, GradientStop};
use deckcraft_model::text::TextBody;
use deckcraft_model::{Presentation, Rgba, Shape, ShapeId, Xfrm};
use deckcraft_pdf::{PageLayout, PdfOptions, export};
use hayro_syntax::content::ops::TypedInstruction;
use hayro_syntax::object::{Dict, Number, Object, Stream};

fn deck() -> Presentation {
    let mut p = deckcraft_model::defaults::new_presentation(None);
    let s = Arc::make_mut(&mut p.slides[0]);
    if let Some(sh) = s.shapes.first_mut() {
        sh.text = Some(TextBody::from_text("Quarterly results"));
    }
    let rect = |id: u32, x: f64, fill: Fill| Shape {
        id: ShapeId(id),
        xfrm: Some(Xfrm::new(x, 300.0, 200.0, 100.0)),
        fill: Some(fill),
        ..Default::default()
    };
    s.shapes.push(rect(900, 40.0, Fill::solid(ColorRef::rgb(Rgba::rgb(0x20, 0x60, 0xC0)))));
    let grad = Gradient {
        stops: vec![
            GradientStop { pos: 0.0, color: ColorRef::rgb(Rgba::rgb(255, 0, 0)) },
            GradientStop { pos: 1.0, color: ColorRef::rgb(Rgba::rgb(0, 0, 255)) },
        ],
        shape: GradientShape::Linear { angle: 30.0, scaled: false },
        rotate_with_shape: true,
        tile: [0.0; 4],
        flip: None,
    };
    s.shapes.push(rect(901, 300.0, Fill::Gradient(grad)));
    p
}

/// (width, height) of every image XObject a page draws.
fn page_images(bytes: &[u8], index: usize) -> Vec<(u32, u32)> {
    let pdf = hayro_syntax::Pdf::new(bytes.to_vec()).expect("pdf");
    let page = &pdf.pages()[index];
    let Some(resources) = page.raw().get::<Dict<'_>>(b"Resources") else { return Vec::new() };
    let Some(xobjects) = resources.get::<Dict<'_>>(b"XObject") else { return Vec::new() };
    let mut out = Vec::new();
    for key in xobjects.keys() {
        let Some(stream) = xobjects.get::<Stream<'_>>(key) else { continue };
        let dict = stream.dict();
        let is_image = dict.get::<hayro_syntax::object::Name<'_>>(b"Subtype").is_some_and(|n| n.as_ref() == b"Image");
        if is_image {
            let num = |k: &[u8]| dict.get::<Number>(k).map(|n| n.as_f64() as u32).unwrap_or(0);
            out.push((num(b"Width"), num(b"Height")));
        }
    }
    out
}

/// The text a page shows, decoded through each font's ToUnicode map (two-byte CIDs).
fn page_text(bytes: &[u8], index: usize) -> String {
    let pdf = hayro_syntax::Pdf::new(bytes.to_vec()).expect("pdf");
    let page = &pdf.pages()[index];
    let resources = page.raw().get::<Dict<'_>>(b"Resources").expect("resources");
    let fonts = resources.get::<Dict<'_>>(b"Font").expect("fonts");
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

fn opts() -> PdfOptions {
    PdfOptions { layout: PageLayout::Slides, dpi: 72.0, ..Default::default() }
}

#[test]
fn default_export_has_no_page_sized_image() {
    let pdf = export(&deck(), &opts()).expect("export");
    let images = page_images(&pdf, 0);
    assert!(images.is_empty(), "solid and gradient shapes must be PDF paths, not images: {images:?}");
}

#[test]
fn default_export_keeps_the_title_as_text() {
    let pdf = export(&deck(), &opts()).expect("export");
    let text: String = page_text(&pdf, 0).chars().filter(|c| !c.is_whitespace()).collect();
    assert!(text.contains("Quarterlyresults"), "{text:?}");
}

#[test]
fn vector_export_is_far_smaller_than_a_200_dpi_raster_of_a_gradient() {
    // A full-slide gradient rasterized at 200 dpi costs hundreds of KB; as a PDF shading it is tiny.
    let mut p = deck();
    let s = Arc::make_mut(&mut p.slides[0]);
    let (w, h) = (p.slide_size.width, p.slide_size.height);
    if let Some(sh) = s.shapes.iter_mut().find(|sh| sh.id == ShapeId(901)) {
        sh.xfrm = Some(Xfrm::new(0.0, 0.0, w, h));
    }
    let pdf = export(&p, &PdfOptions { dpi: 200.0, ..opts() }).expect("export");
    assert!(pdf.len() < 120_000, "{} bytes", pdf.len());
}
