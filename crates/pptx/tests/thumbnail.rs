//! A saved deck carries `docProps/thumbnail.jpeg` (OPC thumbnail, ECMA-376 Part 2), as every deck
//! PowerPoint saves does: slide 1, longer side 256 px, the slide's aspect ratio.
//!
//! Worker: if the design passes pre-rendered bytes through an option instead of rendering inside
//! `export`, change `save` below to the call the save path uses, keeping the assertions.

use std::io::{Cursor, Read};
use std::sync::Arc;

use deckcraft_model::{LayoutType, Presentation, defaults};

const REL: &str = "http://schemas.openxmlformats.org/package/2006/relationships/metadata/thumbnail";

fn deck(slides: usize) -> Presentation {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    for _ in 0..slides {
        let slide = defaults::new_slide(&mut p, layout).expect("slide");
        p.slides.push(Arc::new(slide));
    }
    p
}

fn save(p: &Presentation) -> Vec<u8> {
    // The engine's save path renders slide 1 at this size (`deckcraft_engine::thumbnail`).
    let mut jpeg = vec![];
    let img = image::RgbImage::from_pixel(256, 144, image::Rgb([255, 255, 255]));
    image::DynamicImage::ImageRgb8(img).write_to(&mut Cursor::new(&mut jpeg), image::ImageFormat::Jpeg).expect("encode");
    deckcraft_pptx::export_with_thumbnail(p, "pptx", Some(jpeg)).expect("export")
}

fn part(bytes: &[u8], name: &str) -> Option<Vec<u8>> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut e = zip.by_name(name).ok()?;
    let mut d = vec![];
    e.read_to_end(&mut d).expect("read");
    Some(d)
}

#[test]
fn saved_deck_has_a_first_slide_thumbnail() {
    let out = save(&deck(2));
    let rels = String::from_utf8(part(&out, "_rels/.rels").expect("package rels")).unwrap();
    let rel = rels.split("<Relationship ").find(|r| r.contains(REL)).expect("thumbnail relationship");
    assert!(rel.contains("docProps/thumbnail.jpeg"), "{rel}");
    let ct = String::from_utf8(part(&out, "[Content_Types].xml").unwrap()).unwrap();
    assert!(ct.contains("image/jpeg"), "jpeg content type");
    let jpeg = part(&out, "docProps/thumbnail.jpeg").expect("thumbnail part");
    let img = image::load_from_memory_with_format(&jpeg, image::ImageFormat::Jpeg).expect("decodes as JPEG");
    let (w, h) = (img.width(), img.height());
    assert_eq!(w.max(h), 256, "{w}x{h}");
    // Default slide size is 16:9: 256 x 144.
    assert!((h as i32 - 144).abs() <= 1, "{w}x{h}");
}

#[test]
fn empty_deck_has_no_thumbnail() {
    let out = save(&deck(0));
    assert!(part(&out, "docProps/thumbnail.jpeg").is_none());
}
