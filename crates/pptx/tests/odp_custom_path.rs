//! OpenDocument (.odp) import: a freeform `draw:custom-shape` (`draw:type="non-primitive"`) keeps its
//! outline from `draw:enhanced-path` (ODF 1.3 Part 3 §19.145) as custom geometry, instead of opening
//! as a rectangle. Equation references and arcs are out of scope and keep today's fallback.

use std::io::{Cursor, Write};

use deckcraft_geom::preset::FillMode;
use deckcraft_model::{CustomPath, Geom, Presentation, Shape};
use zip::write::SimpleFileOptions;

const NS: &str = r##"xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:style="urn:oasis:names:tc:opendocument:xmlns:style:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" xmlns:draw="urn:oasis:names:tc:opendocument:xmlns:drawing:1.0" xmlns:fo="urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0" xmlns:svg="urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0" xmlns:presentation="urn:oasis:names:tc:opendocument:xmlns:presentation:1.0" xmlns:xlink="http://www.w3.org/1999/xlink""##;

/// A one-slide .odp whose page holds `page` (drawing elements).
fn odp(page: &str) -> Vec<u8> {
    let content = format!(
        r##"<?xml version="1.0"?><office:document-content {NS}><office:body><office:presentation><draw:page draw:name="One">{page}</draw:page></office:presentation></office:body></office:document-content>"##
    );
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let stored = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    z.start_file("mimetype", stored).expect("start");
    z.write_all(b"application/vnd.oasis.opendocument.presentation").expect("write");
    z.start_file("content.xml", stored).expect("start");
    z.write_all(content.as_bytes()).expect("write");
    z.finish().expect("finish").into_inner()
}

/// The only shape of a one-slide deck holding one custom shape with this geometry.
fn shape(kind: Option<&str>, view_box: &str, path: &str) -> Shape {
    let ty = kind.map(|k| format!(r#" draw:type="{k}""#)).unwrap_or_default();
    let page = format!(
        r#"<draw:custom-shape draw:name="Free" svg:x="1in" svg:y="1in" svg:width="2in" svg:height="1in"><draw:enhanced-geometry svg:viewBox="{view_box}"{ty} draw:enhanced-path="{path}"/></draw:custom-shape>"#
    );
    let p: Presentation = deckcraft_pptx::import_odp(&odp(&page)).expect("import");
    let shapes = &p.slides[0].shapes;
    assert_eq!(shapes.len(), 1, "{:?}", shapes.iter().map(|s| &s.name).collect::<Vec<_>>());
    shapes[0].clone()
}

fn paths(s: &Shape) -> &[CustomPath] {
    match &s.geom {
        Geom::Custom { paths, .. } => paths,
        g => panic!("expected custom geometry, got {g:?}"),
    }
}

fn path(w: f64, h: f64, d: &str, fill: FillMode, stroke: bool) -> CustomPath {
    CustomPath { w, h, d: d.into(), fill, stroke }
}

#[test]
fn a_non_primitive_triangle_keeps_its_outline() {
    let s = shape(Some("non-primitive"), "0 0 100 80", "M 0 0 L 100 0 50 80 Z N");
    assert_eq!(paths(&s), [path(100.0, 80.0, "M 0 0 L 100 0 L 50 80 Z", FillMode::Norm, true)]);
}

#[test]
fn n_starts_a_new_sub_path_and_f_and_s_turn_off_fill_and_stroke() {
    let s = shape(Some("non-primitive"), "0 0 10 10", "M 0 0 L 10 0 L 10 10 Z N M 2 2 L 8 8 F N M 1 9 L 9 1 S N");
    assert_eq!(
        paths(&s),
        [
            path(10.0, 10.0, "M 0 0 L 10 0 L 10 10 Z", FillMode::Norm, true),
            path(10.0, 10.0, "M 2 2 L 8 8", FillMode::None, true),
            path(10.0, 10.0, "M 1 9 L 9 1", FillMode::Norm, false),
        ]
    );
}

#[test]
fn curves_commas_and_a_view_box_origin_are_read() {
    // No draw:type at all; the viewBox starts at (10, 20), so every point moves by (-10, -20).
    let s = shape(None, "10 20 100 100", "M 10,20 C 30 20 50 40 60 60 Q 80 80 110 120 Z");
    assert_eq!(paths(&s), [path(100.0, 100.0, "M 0 0 C 20 0 40 20 50 40 Q 70 60 100 100 Z", FillMode::Norm, true)]);
}

#[test]
fn fractional_coordinates_keep_their_fraction() {
    let s = shape(Some("non-primitive"), "0 0 21600 21600", "M 0.5 0 L 21600 10800.25 L 0 21600 Z");
    assert_eq!(paths(&s), [path(21600.0, 21600.0, "M 0.5 0 L 21600 10800.25 L 0 21600 Z", FillMode::Norm, true)]);
}

#[test]
fn paths_with_equations_or_arcs_and_known_presets_keep_todays_geometry() {
    // Equation reference: out of scope, falls back to the rectangle as today.
    let s = shape(Some("non-primitive"), "0 0 100 100", "M ?f0 0 L 100 100 Z N");
    assert_eq!(s.geom.preset_name(), Some("rect"));
    // Arc: out of scope.
    let s = shape(Some("non-primitive"), "0 0 100 100", "M 0 0 A 0 0 100 100 0 0 100 100 N");
    assert_eq!(s.geom.preset_name(), Some("rect"));
    // A known preset keeps its preset even with a path.
    let s = shape(Some("ellipse"), "0 0 21600 21600", "M 0 0 L 21600 21600 N");
    assert_eq!(s.geom.preset_name(), Some("ellipse"));
}
