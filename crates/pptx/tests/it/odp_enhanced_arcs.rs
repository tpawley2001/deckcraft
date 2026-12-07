//! OpenDocument (.odp): angle-ellipse arcs (`U`), elliptical quadrants (`X`/`Y`) and formulas nested
//! past the depth limit in `draw:enhanced-path` custom shapes (ODF 1.3 Part 3 §19.145, §19.171).

use std::io::{Cursor, Write};

use deckcraft_model::{Geom, Shape};
use zip::write::SimpleFileOptions;

const NS: &str = r##"xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:draw="urn:oasis:names:tc:opendocument:xmlns:drawing:1.0" xmlns:svg="urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0""##;

fn shape(path: &str, equations: &str) -> Shape {
    let content = format!(
        r##"<?xml version="1.0"?><office:document-content {NS}><office:body><office:presentation><draw:page draw:name="One"><draw:custom-shape svg:x="1in" svg:y="1in" svg:width="2in" svg:height="2in"><draw:enhanced-geometry svg:viewBox="0 0 100 100" draw:type="non-primitive" draw:enhanced-path="{path}">{equations}</draw:enhanced-geometry></draw:custom-shape></draw:page></office:presentation></office:body></office:document-content>"##
    );
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let stored = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    z.start_file("mimetype", stored).expect("start");
    z.write_all(b"application/vnd.oasis.opendocument.presentation").expect("write");
    z.start_file("content.xml", stored).expect("start");
    z.write_all(content.as_bytes()).expect("write");
    let p = deckcraft_pptx::import_odp(&z.finish().expect("finish").into_inner()).expect("import");
    p.slides[0].shapes[0].clone()
}

fn d(s: &Shape) -> String {
    match &s.geom {
        Geom::Custom { paths, .. } => paths[0].d.clone(),
        g => panic!("expected custom geometry, got {g:?}"),
    }
}

fn bounds(d: &str) -> (f64, f64, f64, f64) {
    let n: Vec<f64> = d.split_whitespace().filter_map(|t| t.parse().ok()).collect();
    n.chunks(2).fold((f64::MAX, f64::MAX, f64::MIN, f64::MIN), |(a, b, c, e), xy| (a.min(xy[0]), b.min(xy[1]), c.max(xy[0]), e.max(xy[1])))
}

#[test]
fn a_full_angle_ellipse_fills_its_box_with_curves() {
    let d = d(&shape("U 50 50 50 50 0 360 Z N", ""));
    assert!(d.starts_with("M 100 50 C ") && !d.contains(['U', 'A']), "{d}");
    let (x0, y0, x1, y1) = bounds(&d);
    assert!(x0.abs() < 1e-6 && y0.abs() < 1e-6 && (x1 - 100.0).abs() < 1e-6 && (y1 - 100.0).abs() < 1e-6, "{d}");
}

#[test]
fn quadrants_curve_to_their_end_points() {
    let d = d(&shape("M 0 50 Y 50 0 100 50 N", ""));
    assert!(d.starts_with("M 0 50 C 0 "), "Y leaves vertically: {d}");
    assert!(d.ends_with(" 100 50"), "{d}");
}

#[test]
fn formulas_nested_too_deep_fall_back_to_the_rectangle() {
    let deep = format!("{}1{}", "(".repeat(10_000), ")".repeat(10_000));
    let s = shape("M ?f0 0 L 10 10 Z N", &format!(r#"<draw:equation draw:name="f0" draw:formula="{deep}"/>"#));
    assert_eq!(s.geom.preset_name(), Some("rect"));
}
