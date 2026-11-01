//! An opened deck's thumbnail is never saved back: the writer renders a fresh one.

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

#[test]
fn imported_thumbnail_is_replaced_after_an_edit() {
    let mut p = defaults::new_presentation(None);
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let first = deckcraft_pptx::export(&p).expect("export");
    // Plant a thumbnail another app made: 16 x 9, solid red.
    let mut stale = vec![];
    let red = image::RgbImage::from_pixel(16, 9, image::Rgb([255, 0, 0]));
    image::DynamicImage::ImageRgb8(red).write_to(&mut Cursor::new(&mut stale), image::ImageFormat::Jpeg).expect("encode");
    let opened = replace(&first, "docProps/thumbnail.jpeg", &stale);
    assert_eq!(part(&opened, "docProps/thumbnail.jpeg").as_deref(), Some(&stale[..]));

    p = deckcraft_pptx::import(&opened).expect("import");
    let slide = defaults::new_slide(&mut p, layout).expect("slide");
    p.slides.insert(0, Arc::new(slide));
    let saved = deckcraft_pptx::export(&p).expect("export");
    let jpeg = part(&saved, "docProps/thumbnail.jpeg").expect("thumbnail part");
    assert_ne!(jpeg, stale, "stale thumbnail written back");
    let img = image::load_from_memory_with_format(&jpeg, image::ImageFormat::Jpeg).expect("decodes as JPEG");
    assert_eq!((img.width(), img.height()), (256, 144));
    let rels = String::from_utf8(part(&saved, "_rels/.rels").expect("package rels")).expect("utf8");
    assert_eq!(rels.matches("relationships/metadata/thumbnail").count(), 1, "{rels}");
}
