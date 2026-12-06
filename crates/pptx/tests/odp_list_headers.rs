//! OpenDocument (.odp) import: list headers (ODF 1.3 Part 3 §5.3.3) and `text:list-level-style-none`
//! levels give no bullet; `text:list-item text:start-value` restarts numbering.

use std::io::{Cursor, Write};

use deckcraft_model::Presentation;
use deckcraft_model::text::{Bullet, Paragraph};
use zip::write::SimpleFileOptions;

const NS: &str = r##"xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:style="urn:oasis:names:tc:opendocument:xmlns:style:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" xmlns:draw="urn:oasis:names:tc:opendocument:xmlns:drawing:1.0" xmlns:fo="urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0" xmlns:svg="urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0" xmlns:presentation="urn:oasis:names:tc:opendocument:xmlns:presentation:1.0" xmlns:xlink="http://www.w3.org/1999/xlink""##;

/// A one-slide .odp: `auto` goes into content.xml's automatic styles, `page` onto the slide.
fn odp(auto: &str, page: &str) -> Vec<u8> {
    let styles = format!(r##"<?xml version="1.0"?><office:document-styles {NS}><office:styles/></office:document-styles>"##);
    let content = format!(
        r##"<?xml version="1.0"?><office:document-content {NS}><office:automatic-styles>{auto}</office:automatic-styles><office:body><office:presentation><draw:page draw:name="One">{page}</draw:page></office:presentation></office:body></office:document-content>"##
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

/// A plain text frame named `name` whose text box holds `body`.
fn frame(name: &str, body: &str) -> String {
    format!(
        r#"<draw:frame draw:name="{name}" svg:x="1in" svg:y="1in" svg:width="6in" svg:height="3in"><draw:text-box>{body}</draw:text-box></draw:frame>"#
    )
}

fn open(auto: &str, page: &str) -> Presentation {
    deckcraft_pptx::import_odp(&odp(auto, page)).expect("import")
}

fn paras<'a>(p: &'a Presentation, name: &str) -> &'a [Paragraph] {
    let s = p.slides[0].shapes.iter().find(|s| s.name == name).unwrap_or_else(|| panic!("no shape {name}"));
    &s.text.as_ref().unwrap_or_else(|| panic!("{name} has no text")).paragraphs
}

fn num(scheme: &str, start_at: u32) -> Option<Bullet> {
    Some(Bullet::AutoNum { scheme: scheme.into(), start_at })
}

/// An outline placeholder (outline placeholders show a bullet unless told otherwise).
fn outline(body: &str) -> String {
    format!(
        r#"<draw:frame draw:name="Body" presentation:class="outline" svg:x="1in" svg:y="1in" svg:width="6in" svg:height="3in"><draw:text-box>{body}</draw:text-box></draw:frame>"#
    )
}

const NUM_STYLE: &str = r##"<text:list-style style:name="N1"><text:list-level-style-number text:level="1" style:num-format="1" style:num-suffix="."/></text:list-style>"##;

#[test]
fn a_list_header_has_no_bullet() {
    let body =
        r#"<text:list><text:list-header><text:p>Head</text:p></text:list-header><text:list-item><text:p>Item</text:p></text:list-item></text:list>"#;
    let p = open("", &outline(body));
    let ps = paras(&p, "Body");
    assert_eq!(ps.len(), 2);
    assert_eq!(ps[0].props.bullet, Some(Bullet::None), "text:list-header paragraphs are not bulleted");
    assert_ne!(ps[1].props.bullet, Some(Bullet::None), "the list item keeps its bullet");
}

#[test]
fn a_none_list_level_has_no_bullet() {
    let style = r##"<text:list-style style:name="L0"><text:list-level-style-none text:level="1"/></text:list-style>"##;
    let body = r#"<text:list text:style-name="L0"><text:list-item><text:p>Plain</text:p></text:list-item></text:list>"#;
    let p = open(style, &outline(body));
    assert_eq!(paras(&p, "Body")[0].props.bullet, Some(Bullet::None));
}

#[test]
fn an_item_start_value_restarts_the_numbering_for_the_rest_of_the_list() {
    let body = r#"<text:list text:style-name="N1"><text:list-item text:start-value="5"><text:p>Five</text:p></text:list-item><text:list-item><text:p>Six</text:p></text:list-item></text:list>"#;
    let p = open(NUM_STYLE, &frame("Box", body));
    let ps = paras(&p, "Box");
    assert_eq!(ps[0].props.bullet, num("arabicPeriod", 5));
    assert_eq!(ps[1].props.bullet, num("arabicPeriod", 5), "the next item continues from 5 (same startAt)");
}
