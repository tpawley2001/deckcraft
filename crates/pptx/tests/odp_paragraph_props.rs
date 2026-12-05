//! OpenDocument (.odp): paragraph spacing, line spacing, left margin and first-line indent
//! (`fo:margin-top`, `fo:margin-bottom`, `fo:line-height`, `style:line-height-at-least`,
//! `fo:margin-left`, `fo:text-indent` on `style:paragraph-properties`, ODF 1.3 Part 3 §17.6 /
//! XSL-FO) and a frame's `fo:wrap-option` open into the paragraph and body properties, and survive
//! Save As .odp.

use std::io::{Cursor, Write};

use deckcraft_geom::Xfrm;
use deckcraft_model::text::{ParaProps, Spacing};
use deckcraft_model::{Geom, LayoutType, Presentation, Shape, ShapeId, TextBody, defaults};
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

/// A paragraph style named `name` with the given `style:paragraph-properties` attributes.
fn pstyle(name: &str, props: &str) -> String {
    format!(r#"<style:style style:name="{name}" style:family="paragraph"><style:paragraph-properties {props}/></style:style>"#)
}

/// A text frame named `name` (graphic style `gstyle`) holding one paragraph styled `pstyle`.
fn frame(name: &str, gstyle: &str, pstyle: &str) -> String {
    format!(
        r#"<draw:frame draw:name="{name}" draw:style-name="{gstyle}" svg:x="1in" svg:y="1in" svg:width="4in" svg:height="1in"><draw:text-box><text:p text:style-name="{pstyle}">Text</text:p></draw:text-box></draw:frame>"#
    )
}

fn open(auto: &str, page: &str) -> Presentation {
    deckcraft_pptx::import_odp(&odp(auto, page)).expect("import")
}

fn body_of<'a>(p: &'a Presentation, name: &str) -> &'a TextBody {
    let s = p.slides[0].shapes.iter().find(|s| s.name == name).unwrap_or_else(|| panic!("no shape {name}"));
    s.text.as_ref().unwrap_or_else(|| panic!("{name} has no text"))
}

fn para_of<'a>(p: &'a Presentation, name: &str) -> &'a ParaProps {
    &body_of(p, name).paragraphs[0].props
}

fn near(got: Option<f64>, want: f64, tol: f64, what: &str) {
    let g = got.unwrap_or_else(|| panic!("{what}: missing, want {want}"));
    assert!((g - want).abs() <= tol, "{what}: got {g}, want {want}");
}

fn pts(s: &Option<Spacing>, what: &str) -> Option<f64> {
    match s {
        Some(Spacing::Pts(v)) => Some(*v),
        other => panic!("{what}: want Spacing::Pts, got {other:?}"),
    }
}

const CM: f64 = 72.0 / 2.54;

#[test]
fn space_before_and_after_open_in_points() {
    let auto = pstyle("P1", r#"fo:margin-top="0.5cm" fo:margin-bottom="0.25in""#);
    let p = open(&auto, &frame("A", "", "P1"));
    let pp = para_of(&p, "A");
    near(pts(&pp.space_before, "space before"), 0.5 * CM, 1e-6, "space before"); // 14.1732 pt
    near(pts(&pp.space_after, "space after"), 18.0, 1e-6, "space after");
}

#[test]
fn line_spacing_opens_as_percent_or_points() {
    let auto = [
        pstyle("P1", r#"fo:line-height="150%""#),
        pstyle("P2", r#"fo:line-height="20pt""#),
        pstyle("P3", r#"style:line-height-at-least="0.5in""#),
        pstyle("P4", r#"fo:line-height="normal""#),
    ]
    .concat();
    let page = [frame("A", "", "P1"), frame("B", "", "P2"), frame("C", "", "P3"), frame("D", "", "P4")].concat();
    let p = open(&auto, &page);
    assert_eq!(para_of(&p, "A").line_spacing, Some(Spacing::Pct(1.5)), "150% is 1.5 lines");
    assert_eq!(para_of(&p, "B").line_spacing, Some(Spacing::Pts(20.0)), "a length is exact points");
    assert_eq!(para_of(&p, "C").line_spacing, Some(Spacing::Pts(36.0)), "at-least opens as points");
    assert_eq!(para_of(&p, "D").line_spacing, None, "normal is single (unset)");
}

#[test]
fn left_margin_and_first_line_indent_open_in_points() {
    let auto = pstyle("P1", r#"fo:margin-left="1cm" fo:text-indent="-0.5cm""#);
    let p = open(&auto, &frame("A", "", "P1"));
    let pp = para_of(&p, "A");
    near(pp.margin_left, CM, 1e-6, "margin left"); // 28.3465 pt
    near(pp.indent, -0.5 * CM, 1e-6, "indent (hanging)"); // -14.1732 pt
}

#[test]
fn no_wrap_frames_open_unwrapped() {
    let auto = format!(
        "{}{}",
        r#"<style:style style:name="gr1" style:family="graphic"><style:graphic-properties fo:wrap-option="no-wrap"/></style:style>"#,
        pstyle("P1", r#"fo:text-align="start""#)
    );
    let p = open(&auto, &frame("A", "gr1", "P1"));
    assert_eq!(body_of(&p, "A").body.wrap, Some(false));
}

#[test]
fn paragraph_spacing_indent_and_wrap_survive_save_as_odp() {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let mut slide = defaults::new_slide(&mut p, layout).expect("slide");
    let id = ShapeId(p.alloc_id().expect("id"));
    let mut body = TextBody::from_text("Spaced text");
    body.body.wrap = Some(false);
    {
        let pp = &mut body.paragraphs[0].props;
        pp.space_before = Some(Spacing::Pts(12.0));
        pp.space_after = Some(Spacing::Pts(6.0));
        pp.line_spacing = Some(Spacing::Pct(1.2));
        pp.margin_left = Some(36.0);
        pp.indent = Some(-18.0);
    }
    slide.shapes.push(Shape {
        id,
        name: "Box".into(),
        xfrm: Some(Xfrm { x: 72.0, y: 72.0, w: 288.0, h: 72.0, ..Default::default() }),
        geom: Geom::preset("rect"),
        text: Some(body),
        ..Default::default()
    });
    p.slides.push(std::sync::Arc::new(slide));

    let bytes = deckcraft_pptx::odp_write::export_odp(&p).expect("export");
    let back = deckcraft_pptx::import_odp(&bytes).expect("import");
    let pp = para_of(&back, "Box");
    // The writer rounds lengths to 0.001 cm (0.028 pt).
    near(pts(&pp.space_before, "space before"), 12.0, 0.03, "space before");
    near(pts(&pp.space_after, "space after"), 6.0, 0.03, "space after");
    assert_eq!(pp.line_spacing, Some(Spacing::Pct(1.2)), "120% line spacing");
    near(pp.margin_left, 36.0, 0.03, "margin left");
    near(pp.indent, -18.0, 0.03, "indent");
    assert_eq!(body_of(&back, "Box").body.wrap, Some(false), "no-wrap survives");
}
