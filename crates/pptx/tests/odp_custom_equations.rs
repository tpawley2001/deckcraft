//! OpenDocument (.odp) import: custom shapes whose `draw:enhanced-path` uses equations (`?name`,
//! `draw:equation`), modifiers (`$N`, `draw:modifiers`) or arc commands keep their outline
//! (ODF 1.3 Part 3 §19.145, §19.170, §19.171) instead of opening as rectangles.

use std::io::{Cursor, Write};

use deckcraft_geom::preset::FillMode;
use deckcraft_model::{CustomPath, Geom, Presentation, Shape};
use zip::write::SimpleFileOptions;

const NS: &str = r##"xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:style="urn:oasis:names:tc:opendocument:xmlns:style:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" xmlns:draw="urn:oasis:names:tc:opendocument:xmlns:drawing:1.0" xmlns:fo="urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0" xmlns:svg="urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0" xmlns:presentation="urn:oasis:names:tc:opendocument:xmlns:presentation:1.0" xmlns:xlink="http://www.w3.org/1999/xlink""##;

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

/// The only shape of a one-slide deck: a `non-primitive` custom shape with this view box, path,
/// extra geometry attributes (`attrs`, e.g. modifiers) and equations (`(name, formula)`).
fn shape(view_box: &str, attrs: &str, path: &str, equations: &[(&str, &str)]) -> Shape {
    let eqs: String = equations.iter().map(|(n, f)| format!(r#"<draw:equation draw:name="{n}" draw:formula="{f}"/>"#)).collect();
    let page = format!(
        r#"<draw:custom-shape draw:name="Free" svg:x="1in" svg:y="1in" svg:width="2in" svg:height="1in"><draw:enhanced-geometry svg:viewBox="{view_box}" draw:type="non-primitive"{attrs} draw:enhanced-path="{path}">{eqs}</draw:enhanced-geometry></draw:custom-shape>"#
    );
    let p: Presentation = deckcraft_pptx::import_odp(&odp(&page)).expect("import");
    let shapes = &p.slides[0].shapes;
    assert_eq!(shapes.len(), 1);
    shapes[0].clone()
}

fn paths(s: &Shape) -> &[CustomPath] {
    match &s.geom {
        Geom::Custom { paths, .. } => paths,
        g => panic!("expected custom geometry, got {g:?}"),
    }
}

fn one(w: f64, h: f64, d: &str) -> [CustomPath; 1] {
    [CustomPath { w, h, d: d.into(), fill: FillMode::Norm, stroke: true }]
}

/// The numbers of a path string, in order.
fn numbers(d: &str) -> Vec<f64> {
    d.split_whitespace().filter_map(|t| t.parse().ok()).collect()
}

#[test]
fn modifiers_and_equations_are_evaluated() {
    // A trapezoid: $0 = 5400 from draw:modifiers, f1 = 21600 - f0.
    let s = shape("0 0 21600 21600", r#" draw:modifiers="5400""#, "M ?f0 0 L ?f1 0 21600 21600 0 21600 Z N", &[("f0", "$0 "), ("f1", "21600-?f0")]);
    assert_eq!(paths(&s), one(21600.0, 21600.0, "M 5400 0 L 16200 0 L 21600 21600 L 0 21600 Z"));
}

#[test]
fn identifiers_functions_and_precedence() {
    // viewBox 100 x 80: width/2 = 50, height*3/4 = 60, min(50, 20) = 20, if(-1, 10, 30) = 30 (condition not > 0),
    // abs(-7) = 7, sqrt(16) + 2 * 3 = 10, (2 + 3) * 4 = 20, max(right - 10, bottom) = max(90, 80) = 90.
    let eqs = [
        ("f0", "width / 2"),
        ("f1", "height*3/4"),
        ("f2", "min(?f0 , 20)"),
        ("f3", "if(-1,10,30)"),
        ("f4", "abs(-7)"),
        ("f5", "sqrt(16)+2*3"),
        ("f6", "(2+3)*4"),
        ("f7", "max(right-10,bottom)"),
    ];
    let s = shape("0 0 100 80", "", "M ?f2 0 L ?f0 ?f1 ?f4 ?f3 ?f5 ?f6 ?f7 0 Z N", &eqs);
    assert_eq!(paths(&s), one(100.0, 80.0, "M 20 0 L 50 60 L 7 30 L 10 20 L 90 0 Z"));
}

#[test]
fn missing_modifier_is_zero_and_equations_may_be_forward_references() {
    // No draw:modifiers: $0 = 0. f0 refers to f1, declared after it.
    let s = shape("0 0 10 10", "", "M $0 0 L ?f0 10 Z N", &[("f0", "?f1+1"), ("f1", "4")]);
    assert_eq!(paths(&s), one(10.0, 10.0, "M 0 0 L 5 10 Z"));
}

#[test]
fn cycles_and_unknown_names_fall_back_to_the_rectangle() {
    let s = shape("0 0 10 10", "", "M ?f0 0 L 10 10 Z N", &[("f0", "?f1"), ("f1", "?f0")]);
    assert_eq!(s.geom.preset_name(), Some("rect"));
    let s = shape("0 0 10 10", "", "M ?f0 0 L 10 10 Z N", &[("f0", "nosuchname+1")]);
    assert_eq!(s.geom.preset_name(), Some("rect"));
    let s = shape("0 0 10 10", "", "M ?f9 0 L 10 10 Z N", &[("f0", "1")]);
    assert_eq!(s.geom.preset_name(), Some("rect"));
}

#[test]
fn a_counter_clockwise_arcto_becomes_curves_through_the_upper_right_quadrant() {
    // Box 0,0-100,100 (centre 50,50); start ray towards (100,50), end ray towards (50,0); A draws a line to the
    // start point first, then counter-clockwise (as seen on the page, y down) up to (50,0).
    let s = shape("0 0 100 100", "", "M 0 50 A 0 0 100 100 100 50 50 0 N", &[]);
    let p = paths(&s);
    assert_eq!(p.len(), 1);
    let d = &p[0].d;
    assert!(d.starts_with("M 0 50 L 100 50 C "), "{d}");
    assert!(!d.contains(['A', 'Q']), "only M L C Z: {d}");
    let n = numbers(d);
    let end = &n[n.len() - 2..];
    assert!((end[0] - 50.0).abs() < 1e-6 && end[1].abs() < 1e-6, "ends at (50, 0): {d}");
    // Every curve point after the line lies in the upper-right quadrant of the box.
    for xy in n[4..].chunks(2) {
        assert!(xy[0] >= 50.0 - 1e-6 && xy[0] <= 100.0 + 1e-6 && xy[1] >= -1e-6 && xy[1] <= 50.0 + 1e-6, "{d}");
    }
}

#[test]
fn a_clockwise_arc_goes_the_other_way_round() {
    // Same rays, clockwise (V: move to the start, no line): from (100,50) down through the bottom, left side
    // and top to (50,0): three quarters, so points reach x = 0 and y = 100.
    let s = shape("0 0 100 100", "", "V 0 0 100 100 100 50 50 0 N", &[]);
    let d = &paths(&s)[0].d;
    assert!(d.starts_with("M 100 50 C "), "{d}");
    let n = numbers(d);
    let (minx, maxy) = n.chunks(2).fold((f64::MAX, f64::MIN), |(a, b), xy| (a.min(xy[0]), b.max(xy[1])));
    assert!(minx.abs() < 1e-6 && (maxy - 100.0).abs() < 1e-6, "passes (0,50) and (50,100): {d}");
    let end = &n[n.len() - 2..];
    assert!((end[0] - 50.0).abs() < 1e-6 && end[1].abs() < 1e-6, "ends at (50, 0): {d}");
}
