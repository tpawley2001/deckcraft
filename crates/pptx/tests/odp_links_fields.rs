//! OpenDocument (.odp): hyperlinks (`text:a`, ODF 1.3 Part 3 §6.1.8) open as web or slide links,
//! slide-number and date fields (`text:page-number` §7.3.4, `text:date` §7.3.2, `text:time` §7.3.3)
//! open as field runs, and both survive Save As .odp.

use std::io::{Cursor, Write};

use deckcraft_model::Presentation;
use deckcraft_model::text::{Action, Run, RunKind};
use zip::write::SimpleFileOptions;

const NS: &str = r##"xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:style="urn:oasis:names:tc:opendocument:xmlns:style:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" xmlns:draw="urn:oasis:names:tc:opendocument:xmlns:drawing:1.0" xmlns:fo="urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0" xmlns:svg="urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0" xmlns:presentation="urn:oasis:names:tc:opendocument:xmlns:presentation:1.0" xmlns:xlink="http://www.w3.org/1999/xlink""##;

/// An .odp whose pages are (name, page content) pairs.
fn odp(pages: &[(&str, &str)]) -> Vec<u8> {
    let styles = format!(r##"<?xml version="1.0"?><office:document-styles {NS}><office:styles/></office:document-styles>"##);
    let body: String = pages.iter().map(|(name, page)| format!(r#"<draw:page draw:name="{name}">{page}</draw:page>"#)).collect();
    let content = format!(
        r##"<?xml version="1.0"?><office:document-content {NS}><office:automatic-styles/><office:body><office:presentation>{body}</office:presentation></office:body></office:document-content>"##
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

/// A text frame named `name` holding one paragraph `para`.
fn frame(name: &str, para: &str) -> String {
    format!(
        r#"<draw:frame draw:name="{name}" svg:x="1in" svg:y="1in" svg:width="6in" svg:height="2in"><draw:text-box><text:p>{para}</text:p></draw:text-box></draw:frame>"#
    )
}

fn runs<'a>(p: &'a Presentation, slide: usize, name: &str) -> &'a [Run] {
    let s = p.slides[slide].shapes.iter().find(|s| s.name == name).unwrap_or_else(|| panic!("no shape {name}"));
    &s.text.as_ref().unwrap_or_else(|| panic!("{name} has no text")).paragraphs[0].runs
}

fn run_with<'a>(rs: &'a [Run], text: &str) -> &'a Run {
    rs.iter().find(|r| r.text == text).unwrap_or_else(|| panic!("no run {text:?} in {rs:?}"))
}

fn reopen(p: &Presentation) -> Presentation {
    let bytes = deckcraft_pptx::odp_write::export_odp(p).expect("save odp");
    deckcraft_pptx::import_odp(&bytes).expect("reopen odp")
}

fn two_pages_with_links() -> Presentation {
    let one = frame(
        "Box",
        r##"Go <text:a xlink:type="simple" xlink:href="https://example.org/a">Site</text:a> or <text:a xlink:type="simple" xlink:href="#Two">Next</text:a> <text:a xlink:type="simple" xlink:href="#Nope">Dead</text:a>"##,
    );
    deckcraft_pptx::import_odp(&odp(&[("One", &one), ("Two", &frame("Other", "Second"))])).expect("import")
}

#[test]
fn web_links_open_as_url_links() {
    let p = two_pages_with_links();
    let rs = runs(&p, 0, "Box");
    let link = run_with(rs, "Site").props.link.as_ref().expect("Site is a link");
    assert!(matches!(&link.action, Action::Url { url } if url == "https://example.org/a"), "{:?}", link.action);
    assert!(run_with(rs, "Go ").props.link.is_none());
}

#[test]
fn page_name_links_open_as_slide_links_and_unknown_pages_drop_the_link() {
    let p = two_pages_with_links();
    let rs = runs(&p, 0, "Box");
    let link = run_with(rs, "Next").props.link.as_ref().expect("Next is a link");
    assert!(matches!(&link.action, Action::Slide { slide } if *slide == p.slides[1].id), "{:?}", link.action);
    assert!(run_with(rs, "Dead").props.link.is_none(), "a link to a missing page is plain text");
}

#[test]
fn page_number_date_and_time_open_as_fields() {
    let para = r#"Slide <text:page-number>3</text:page-number> on <text:date>12/4/2026</text:date> at <text:time>16:30</text:time>"#;
    let p = deckcraft_pptx::import_odp(&odp(&[("One", &frame("Box", para))])).expect("import");
    let rs = runs(&p, 0, "Box");
    assert_eq!(run_with(rs, "3").kind, RunKind::Field { field: "slidenum".into() });
    assert_eq!(run_with(rs, "12/4/2026").kind, RunKind::Field { field: "datetime".into() });
    assert_eq!(run_with(rs, "16:30").kind, RunKind::Field { field: "datetime".into() });
    assert_eq!(run_with(rs, "Slide ").kind, RunKind::Text);
}

#[test]
fn fields_survive_save_as_odp() {
    let para = r#"Slide <text:page-number>3</text:page-number> on <text:date>12/4/2026</text:date>"#;
    let p = reopen(&deckcraft_pptx::import_odp(&odp(&[("One", &frame("Box", para))])).expect("import"));
    let rs = runs(&p, 0, "Box");
    assert_eq!(run_with(rs, "3").kind, RunKind::Field { field: "slidenum".into() });
    assert_eq!(run_with(rs, "12/4/2026").kind, RunKind::Field { field: "datetime".into() });
}

#[test]
fn web_and_slide_links_survive_save_as_odp() {
    let p = reopen(&two_pages_with_links());
    let rs = runs(&p, 0, "Box");
    let site = run_with(rs, "Site").props.link.as_ref().expect("Site is still a link");
    assert!(matches!(&site.action, Action::Url { url } if url == "https://example.org/a"), "{:?}", site.action);
    let next = run_with(rs, "Next").props.link.as_ref().expect("Next is still a link");
    assert!(matches!(&next.action, Action::Slide { slide } if *slide == p.slides[1].id), "{:?}", next.action);
}
