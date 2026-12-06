//! OpenDocument (.odp): footer, date and slide-number declarations (`presentation:footer-decl`,
//! `presentation:date-time-decl`, the drawing-page `presentation:display-*` flags, ODF 1.3 Part 3)
//! open as the slide's Footer / Date / Slide Number placeholders and survive Save As .odp.

use std::io::{Cursor, Write};

use deckcraft_model::text::RunKind;
use deckcraft_model::{PhType, Presentation, Shape};
use zip::write::SimpleFileOptions;

const NS: &str = r##"xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:style="urn:oasis:names:tc:opendocument:xmlns:style:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" xmlns:draw="urn:oasis:names:tc:opendocument:xmlns:drawing:1.0" xmlns:svg="urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0" xmlns:presentation="urn:oasis:names:tc:opendocument:xmlns:presentation:1.0" xmlns:xlink="http://www.w3.org/1999/xlink""##;

const MASTER: &str = r#"<office:master-styles><style:master-page style:name="M1"><draw:frame presentation:class="footer" svg:x="3in" svg:y="7in" svg:width="4in" svg:height="0.5in"><draw:text-box><text:p><presentation:footer/></text:p></draw:text-box></draw:frame></style:master-page></office:master-styles>"#;

fn odp(master: &str, decls: &str, dp: &str, page_attrs: &str, page: &str) -> Vec<u8> {
    let styles = format!(r##"<?xml version="1.0"?><office:document-styles {NS}><office:styles/>{master}</office:document-styles>"##);
    let content = format!(
        r##"<?xml version="1.0"?><office:document-content {NS}><office:automatic-styles><style:style style:name="dp1" style:family="drawing-page"><style:drawing-page-properties {dp}/></style:style></office:automatic-styles><office:body><office:presentation>{decls}<draw:page draw:name="One" draw:style-name="dp1" {page_attrs}>{page}</draw:page></office:presentation></office:body></office:document-content>"##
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

const DECLS: &str = r#"<presentation:footer-decl presentation:name="ftr1">Company Confidential</presentation:footer-decl><presentation:date-time-decl presentation:name="dtd1" presentation:source="fixed">4 July 1776</presentation:date-time-decl><presentation:date-time-decl presentation:name="dtd2" presentation:source="current">04/12/2026</presentation:date-time-decl>"#;
const ALL_ON: &str = r#"presentation:display-footer="true" presentation:display-date-time="true" presentation:display-page-number="true""#;
const BODY: &str = r#"<draw:frame draw:name="Box" svg:x="1in" svg:y="1in" svg:width="4in" svg:height="1in"><draw:text-box><text:p>Body</text:p></draw:text-box></draw:frame>"#;

fn open(dp: &str, page_attrs: &str, page: &str) -> Presentation {
    deckcraft_pptx::import_odp(&odp(MASTER, DECLS, dp, page_attrs, page)).expect("import")
}

fn of(p: &Presentation, k: PhType) -> Vec<&Shape> {
    p.slides[0].shapes.iter().filter(|s| s.ph_type() == Some(k)).collect()
}

fn text(s: &Shape) -> String {
    s.text.as_ref().map(|t| t.text()).unwrap_or_default()
}

fn first_field(s: &Shape) -> Option<String> {
    let run = s.text.as_ref()?.paragraphs.first()?.runs.first()?;
    match &run.kind {
        RunKind::Field { field } => Some(field.clone()),
        _ => None,
    }
}

const USE_FIXED: &str = r#"draw:master-page-name="M1" presentation:use-footer-name="ftr1" presentation:use-date-time-name="dtd1""#;

#[test]
fn declared_footer_fixed_date_and_slide_number_open_as_placeholders() {
    let p = open(ALL_ON, USE_FIXED, BODY);
    let (f, d, n) = (of(&p, PhType::Footer), of(&p, PhType::Date), of(&p, PhType::SlideNum));
    assert_eq!((f.len(), d.len(), n.len()), (1, 1, 1), "{:?}", p.slides[0].shapes.iter().map(|s| (&s.name, s.ph_type())).collect::<Vec<_>>());
    assert_eq!(text(f[0]), "Company Confidential");
    assert_eq!(text(d[0]), "4 July 1776");
    assert_eq!(first_field(d[0]), None, "a fixed date is plain text");
    assert_eq!(first_field(n[0]).as_deref(), Some("slidenum"));
    let hf = &p.header_footer;
    assert!(hf.footer && hf.date && hf.slide_number, "{hf:?}");
    assert_eq!((hf.footer_text.as_str(), hf.date_text.as_str()), ("Company Confidential", "4 July 1776"));
    assert!(p.slides[0].shapes.iter().any(|s| s.ph.is_none() && text(s) == "Body"), "other frames still open");
}

#[test]
fn footer_takes_the_master_pages_footer_frame_position() {
    let p = open(ALL_ON, USE_FIXED, BODY);
    let x = of(&p, PhType::Footer)[0].xfrm.expect("positioned by the master's footer frame");
    for (got, want) in [(x.x, 216.0), (x.y, 504.0), (x.w, 288.0), (x.h, 36.0)] {
        assert!((got - want).abs() < 0.01, "{x:?}");
    }
}

#[test]
fn a_current_date_opens_as_an_automatic_date_field() {
    let p = open(ALL_ON, r#"presentation:use-date-time-name="dtd2""#, BODY);
    let d = of(&p, PhType::Date);
    assert_eq!(d.len(), 1);
    assert!(first_field(d[0]).is_some_and(|f| f.starts_with("datetime")), "{:?}", d[0].text);
    assert_eq!(p.header_footer.date_text, "", "automatic dates keep no fixed text");
}

#[test]
fn display_flags_false_hide_them_even_when_declared() {
    let off = r#"presentation:display-footer="false" presentation:display-date-time="false" presentation:display-page-number="false""#;
    let p = open(off, USE_FIXED, BODY);
    for k in [PhType::Footer, PhType::Date, PhType::SlideNum] {
        assert!(of(&p, k).is_empty(), "{k:?}");
    }
    assert!(!p.header_footer.footer && !p.header_footer.date && !p.header_footer.slide_number);
}

#[test]
fn a_page_frame_with_the_footer_class_is_the_footer_not_a_second_one() {
    let page = format!(
        r#"{BODY}<draw:frame presentation:class="footer" svg:x="1in" svg:y="6in" svg:width="3in" svg:height="0.5in"><draw:text-box><text:p>Inline</text:p></draw:text-box></draw:frame>"#
    );
    let p = open(ALL_ON, USE_FIXED, &page);
    let f = of(&p, PhType::Footer);
    assert_eq!(f.len(), 1);
    assert_eq!(text(f[0]), "Inline");
    assert!(!p.slides[0].shapes.iter().any(|s| s.ph.is_none() && text(s) == "Inline"));
}

#[test]
fn placeholders_survive_save_as_odp_once() {
    let p = open(ALL_ON, USE_FIXED, BODY);
    let bytes = deckcraft_pptx::odp_write::export_odp(&p).expect("save odp");
    let q = deckcraft_pptx::import_odp(&bytes).expect("reopen");
    let (f, d, n) = (of(&q, PhType::Footer), of(&q, PhType::Date), of(&q, PhType::SlideNum));
    assert_eq!((f.len(), d.len(), n.len()), (1, 1, 1), "{:?}", q.slides[0].shapes.iter().map(|s| (&s.name, s.ph_type())).collect::<Vec<_>>());
    assert_eq!(text(f[0]), "Company Confidential");
    assert_eq!(text(d[0]), "4 July 1776");
    assert!(!q.slides[0].shapes.iter().any(|s| s.ph.is_none() && text(s).contains("Company Confidential")), "no loose copy");
    assert!(q.header_footer.footer && q.header_footer.slide_number);
}

#[test]
fn a_slide_without_them_saves_display_flags_off() {
    let off = r#"presentation:display-footer="false" presentation:display-date-time="false" presentation:display-page-number="false""#;
    let p = open(off, USE_FIXED, BODY);
    let bytes = deckcraft_pptx::odp_write::export_odp(&p).expect("save odp");
    let q = deckcraft_pptx::import_odp(&bytes).expect("reopen");
    for k in [PhType::Footer, PhType::Date, PhType::SlideNum] {
        assert!(of(&q, k).is_empty(), "{k:?}");
    }
}
