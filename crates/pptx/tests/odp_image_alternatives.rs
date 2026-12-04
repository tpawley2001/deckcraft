//! OpenDocument (.odp) import: a `draw:frame` holding several `draw:image` alternatives (ODF 1.3 Part 3
//! §10.4.2) opens the first one that can be drawn; an SVG-only frame still opens as a picture.

use std::io::{Cursor, Write};

use deckcraft_model::{Presentation, ShapeKind};
use zip::write::SimpleFileOptions;

const PNG: &[u8] = &[
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01,
    0x08, 0x06, 0x00, 0x00, 0x00, 0x1f, 0x15, 0xc4, 0x89, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0xf8, 0xcf, 0xc0, 0xf0,
    0x1f, 0x00, 0x05, 0x00, 0x01, 0xff, 0x89, 0x99, 0x3d, 0x1d, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
];
const SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect width="10" height="10" fill="red"/></svg>"#;

const NS: &str = r##"xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:style="urn:oasis:names:tc:opendocument:xmlns:style:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" xmlns:draw="urn:oasis:names:tc:opendocument:xmlns:drawing:1.0" xmlns:fo="urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0" xmlns:svg="urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0" xmlns:presentation="urn:oasis:names:tc:opendocument:xmlns:presentation:1.0" xmlns:xlink="http://www.w3.org/1999/xlink""##;

/// One slide holding one frame whose children are `frame_body`; `files` are extra package entries.
fn odp(frame_body: &str, files: &[(&str, &[u8])]) -> Vec<u8> {
    let content = format!(
        r##"<?xml version="1.0"?><office:document-content {NS}><office:body><office:presentation><draw:page draw:name="One"><draw:frame svg:x="1cm" svg:y="1cm" svg:width="4cm" svg:height="4cm">{frame_body}</draw:frame></draw:page></office:presentation></office:body></office:document-content>"##
    );
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let stored = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    z.start_file("mimetype", stored).expect("start");
    z.write_all(b"application/vnd.oasis.opendocument.presentation").expect("write");
    z.start_file("content.xml", stored).expect("start");
    z.write_all(content.as_bytes()).expect("write");
    for (name, data) in files {
        z.start_file(*name, stored).expect("start");
        z.write_all(data).expect("write");
    }
    z.finish().expect("finish").into_inner()
}

/// The picture on the only slide: (content type, bytes).
fn picture(p: &Presentation) -> (String, Vec<u8>) {
    let s = p.slides.first().expect("a slide");
    let media = s
        .shapes
        .iter()
        .find_map(|sh| match &sh.kind {
            ShapeKind::Picture { fill } => Some(fill.media),
            _ => None,
        })
        .expect("a picture shape");
    let m = p.media.iter().find(|m| m.id == media).expect("media item");
    (m.content_type.clone(), m.data.to_vec())
}

#[test]
fn svg_then_png_opens_the_png() {
    let bytes = odp(
        r#"<draw:image xlink:href="Pictures/a.svg"/><draw:image xlink:href="Pictures/a.png"/>"#,
        &[("Pictures/a.svg", SVG), ("Pictures/a.png", PNG)],
    );
    let (ct, data) = picture(&deckcraft_pptx::import_odp(&bytes).expect("import"));
    assert_eq!(ct, "image/png");
    assert_eq!(data, PNG);
}

#[test]
fn single_png_is_unchanged() {
    let bytes = odp(r#"<draw:image xlink:href="Pictures/a.png"/>"#, &[("Pictures/a.png", PNG)]);
    let (ct, data) = picture(&deckcraft_pptx::import_odp(&bytes).expect("import"));
    assert_eq!(ct, "image/png");
    assert_eq!(data, PNG);
}

#[test]
fn svg_only_still_opens_as_a_picture() {
    let bytes = odp(r#"<draw:image xlink:href="Pictures/a.svg"/>"#, &[("Pictures/a.svg", SVG)]);
    let (_, data) = picture(&deckcraft_pptx::import_odp(&bytes).expect("import"));
    assert_eq!(data, SVG);
}

#[test]
fn missing_first_alternative_falls_through_to_the_next() {
    let bytes = odp(r#"<draw:image xlink:href="Pictures/gone.png"/><draw:image xlink:href="Pictures/a.png"/>"#, &[("Pictures/a.png", PNG)]);
    let (_, data) = picture(&deckcraft_pptx::import_odp(&bytes).expect("import"));
    assert_eq!(data, PNG);
}

#[test]
fn object_replacement_without_extension_is_sniffed() {
    let bytes = odp(
        r#"<draw:object xlink:href="./Object 1"/><draw:image xlink:href="./ObjectReplacements/Object 1"/>"#,
        &[("ObjectReplacements/Object 1", PNG)],
    );
    let (ct, data) = picture(&deckcraft_pptx::import_odp(&bytes).expect("import"));
    assert_eq!(ct, "image/png");
    assert_eq!(data, PNG);
}
