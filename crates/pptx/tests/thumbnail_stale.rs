//! An opened deck's thumbnail is never saved back: the caller's fresh one replaces it, or none.

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_model::{LayoutType, defaults};

fn part(bytes: &[u8], name: &str) -> Option<Vec<u8>> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut e = zip.by_name(name).ok()?;
    let mut d = vec![];
    e.read_to_end(&mut d).expect("read");
    Some(d)
}

/// `bytes` with `name` replaced by `data`.
fn replace(bytes: &[u8], name: &str, data: &[u8]) -> Vec<u8> {
    let mut zin = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut zw = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..zin.len() {
        let mut e = zin.by_index(i).expect("entry");
        let n = e.name().to_string();
        let mut d = vec![];
        e.read_to_end(&mut d).expect("read");
        zw.start_file(n.as_str(), zip::write::SimpleFileOptions::default()).expect("start");
        zw.write_all(if n == name { data } else { &d }).expect("write");
    }
    zw.finish().expect("finish").into_inner()
}

fn jpeg(w: u32, h: u32, rgb: [u8; 3]) -> Vec<u8> {
    let mut out = vec![];
    let img = image::RgbImage::from_pixel(w, h, image::Rgb(rgb));
    image::DynamicImage::ImageRgb8(img).write_to(&mut Cursor::new(&mut out), image::ImageFormat::Jpeg).expect("encode");
    out
}

/// A package whose thumbnail is `stale`, opened and given a new first slide.
fn opened_and_edited(stale: &[u8]) -> deckcraft_model::Presentation {
    let p = defaults::new_presentation(None);
    let first = deckcraft_pptx::export_with_thumbnail(&p, "pptx", Some(jpeg(16, 9, [0, 0, 255]))).expect("export");
    let opened = replace(&first, "docProps/thumbnail.jpeg", stale);
    assert_eq!(part(&opened, "docProps/thumbnail.jpeg").as_deref(), Some(stale));
    let mut p = deckcraft_pptx::import(&opened).expect("import");
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let slide = defaults::new_slide(&mut p, layout).expect("slide");
    p.slides.insert(0, Arc::new(slide));
    p
}

fn thumbnail_rels(bytes: &[u8]) -> usize {
    String::from_utf8(part(bytes, "_rels/.rels").expect("package rels")).expect("utf8").matches("relationships/metadata/thumbnail").count()
}

#[test]
fn imported_thumbnail_is_replaced_after_an_edit() {
    // A thumbnail another app made: 16 x 9, solid red.
    let stale = jpeg(16, 9, [255, 0, 0]);
    let fresh = jpeg(256, 144, [255, 255, 255]);
    let p = opened_and_edited(&stale);
    let saved = deckcraft_pptx::export_with_thumbnail(&p, "pptx", Some(fresh.clone())).expect("export");
    assert_eq!(part(&saved, "docProps/thumbnail.jpeg"), Some(fresh));
    assert_eq!(thumbnail_rels(&saved), 1);
}

#[test]
fn imported_thumbnail_is_dropped_without_a_fresh_one() {
    let stale = jpeg(16, 9, [255, 0, 0]);
    let p = opened_and_edited(&stale);
    let saved = deckcraft_pptx::export(&p).expect("export");
    assert_eq!(part(&saved, "docProps/thumbnail.jpeg"), None, "stale thumbnail written back");
    assert_eq!(thumbnail_rels(&saved), 0);
    let ct = String::from_utf8(part(&saved, "[Content_Types].xml").expect("content types")).expect("utf8");
    assert!(!ct.contains("thumbnail"), "{ct}");
}
