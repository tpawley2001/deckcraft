//! OpenDocument (.odp): slide comments (`office:annotation` on a `draw:page`, ODF 1.3 Part 3
//! §14.1, and the older `officeooo:annotation`) open as slide comments and survive Save As .odp.

use std::io::{Cursor, Write};

use deckcraft_model::Presentation;
use zip::write::SimpleFileOptions;

const NS: &str = r##"xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:officeooo="http://openoffice.org/2009/office" xmlns:style="urn:oasis:names:tc:opendocument:xmlns:style:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" xmlns:draw="urn:oasis:names:tc:opendocument:xmlns:drawing:1.0" xmlns:svg="urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0" xmlns:presentation="urn:oasis:names:tc:opendocument:xmlns:presentation:1.0" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:meta="urn:oasis:names:tc:opendocument:xmlns:meta:1.0" xmlns:xlink="http://www.w3.org/1999/xlink""##;

fn odp(page: &str) -> Vec<u8> {
    let styles = format!(r##"<?xml version="1.0"?><office:document-styles {NS}><office:styles/></office:document-styles>"##);
    let content = format!(
        r##"<?xml version="1.0"?><office:document-content {NS}><office:automatic-styles/><office:body><office:presentation><draw:page draw:name="One">{page}</draw:page></office:presentation></office:body></office:document-content>"##
    );
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let stored = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    z.start_file("mimetype", stored).expect("start");
    z.write_all(b"application/vnd.oasis.opendocument.presentation").expect("write");
    z.start_file("styles.xml", stored).expect("start");
    z.write_all(styles.as_bytes()).expect("write");
    z.start_file("content.xml", stored).expect("start");
    z.write_all(content.as_bytes()).expect("write");
    z.finish().expect("finish").into_inner()
}

const PAGE: &str = r#"<draw:frame draw:name="Box" svg:x="1in" svg:y="1in" svg:width="4in" svg:height="1in"><draw:text-box><text:p>Body</text:p></draw:text-box></draw:frame><office:annotation svg:x="1in" svg:y="2.54cm" svg:width="2cm" svg:height="1cm"><dc:creator>Ann Lee</dc:creator><dc:date>2026-12-04T10:15:00</dc:date><meta:creator-initials>AnL</meta:creator-initials><text:p>Check this</text:p><text:p>second line</text:p></office:annotation><officeooo:annotation svg:x="144pt" svg:y="36pt"><dc:creator>Bo Ray</dc:creator><dc:date>2026-12-03T09:00:00</dc:date><text:p>Older form</text:p></officeooo:annotation>"#;

fn open() -> Presentation {
    deckcraft_pptx::import_odp(&odp(PAGE)).expect("import")
}

#[test]
fn page_annotations_open_as_comments() {
    let p = open();
    let c = &p.slides[0].comments;
    assert_eq!(c.len(), 2, "{c:?}");
    assert_eq!((c[0].author.as_str(), c[0].initials.as_str(), c[0].date.as_str()), ("Ann Lee", "AnL", "2026-12-04T10:15:00"));
    assert_eq!(c[0].text, "Check this\nsecond line");
    assert!((c[0].x - 72.0).abs() < 1e-6 && (c[0].y - 72.0).abs() < 1e-6, "({}, {})", c[0].x, c[0].y);
    assert!(!c[0].resolved && c[0].replies.is_empty() && c[0].shape.is_none());
}

#[test]
fn the_older_officeooo_form_opens_and_initials_default_from_the_author() {
    let p = open();
    let c = &p.slides[0].comments[1];
    assert_eq!((c.author.as_str(), c.initials.as_str(), c.text.as_str()), ("Bo Ray", "BR", "Older form"));
    assert!((c.x - 144.0).abs() < 1e-6 && (c.y - 36.0).abs() < 1e-6, "({}, {})", c.x, c.y);
}

#[test]
fn comments_survive_save_as_odp() {
    let p = open();
    let bytes = deckcraft_pptx::odp_write::export_odp(&p).expect("save odp");
    let q = deckcraft_pptx::import_odp(&bytes).expect("reopen");
    let (a, b) = (&p.slides[0].comments, &q.slides[0].comments);
    assert_eq!(b.len(), 2, "{b:?}");
    for (x, y) in a.iter().zip(b) {
        assert_eq!((&x.author, &x.initials, &x.date, &x.text), (&y.author, &y.initials, &y.date, &y.text));
        assert!((x.x - y.x).abs() < 0.01 && (x.y - y.y).abs() < 0.01);
    }
}

#[test]
fn replies_are_written_after_their_parent_so_no_text_is_lost() {
    let mut p = open();
    let slide = std::sync::Arc::make_mut(&mut p.slides[0]);
    let mut reply = slide.comments[0].clone();
    reply.author = "Cy Dee".into();
    reply.initials = "CD".into();
    reply.text = "Done".into();
    slide.comments[0].replies.push(reply);
    let bytes = deckcraft_pptx::odp_write::export_odp(&p).expect("save odp");
    let q = deckcraft_pptx::import_odp(&bytes).expect("reopen");
    let texts: Vec<&str> = q.slides[0].comments.iter().map(|c| c.text.as_str()).collect();
    assert_eq!(texts, ["Check this\nsecond line", "Done", "Older form"]);
}

#[test]
fn a_page_without_annotations_has_no_comments() {
    let p = deckcraft_pptx::import_odp(&odp(r#"<draw:frame draw:name="Box" svg:x="1in" svg:y="1in" svg:width="4in" svg:height="1in"><draw:text-box><text:p>Body</text:p></draw:text-box></draw:frame>"#)).expect("import");
    assert!(p.slides[0].comments.is_empty());
}
