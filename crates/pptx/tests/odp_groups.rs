//! OpenDocument (.odp) import: a grouped drawing (`draw:g`, ODF 1.3 Part 3 §10.3.15) opens as one
//! group shape whose children keep their slide positions (child space = the group's box), instead of
//! being flattened into the slide.

use std::io::{Cursor, Write};

use deckcraft_model::{Presentation, Shape, ShapeKind, Xfrm};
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

fn open(page: &str) -> Presentation {
    deckcraft_pptx::import_odp(&odp(page)).expect("import")
}

fn rect(name: &str, x: f64, y: f64, w: f64, h: f64) -> String {
    format!(r#"<draw:rect draw:name="{name}" svg:x="{x}in" svg:y="{y}in" svg:width="{w}in" svg:height="{h}in"/>"#)
}

fn ellipse(name: &str, x: f64, y: f64, w: f64, h: f64) -> String {
    format!(r#"<draw:ellipse draw:name="{name}" svg:x="{x}in" svg:y="{y}in" svg:width="{w}in" svg:height="{h}in"/>"#)
}

/// Inches to points.
fn pt(inches: f64) -> f64 {
    inches * 72.0
}

fn bx(x: &Xfrm) -> (f64, f64, f64, f64) {
    (x.x, x.y, x.w, x.h)
}

fn names(shapes: &[Shape]) -> Vec<&str> {
    shapes.iter().map(|s| s.name.as_str()).collect()
}

/// The group's children and child space, panicking with the shape kind when it isn't a group.
fn group(s: &Shape) -> (&[Shape], &Xfrm) {
    match &s.kind {
        ShapeKind::Group { children, child } => (children, child),
        _ => panic!("{} is a {}, not a group", s.name, s.kind_name()),
    }
}

#[test]
fn a_group_opens_as_one_group_with_its_children_in_place() {
    let page = format!(r#"<draw:g draw:name="Logo">{}{}</draw:g>"#, rect("A", 1.0, 2.0, 2.0, 1.0), ellipse("B", 4.0, 1.0, 1.0, 3.0));
    let p = open(&page);
    let shapes = &p.slides[0].shapes;
    assert_eq!(names(shapes), ["Logo"], "flattened: {:?}", names(shapes));
    let g = &shapes[0];
    let (kids, child) = group(g);
    // Union of A (1..3 in, 2..3 in) and B (4..5 in, 1..4 in): x 1..5 in, y 1..4 in.
    let union = (pt(1.0), pt(1.0), pt(4.0), pt(3.0));
    assert_eq!(bx(g.xfrm.as_ref().expect("group box")), union);
    assert_eq!(bx(child), union, "child space must equal the group box (children keep slide positions)");
    assert_eq!(names(kids), ["A", "B"]);
    assert_eq!(bx(kids[0].xfrm.as_ref().unwrap()), (pt(1.0), pt(2.0), pt(2.0), pt(1.0)));
    assert_eq!(bx(kids[1].xfrm.as_ref().unwrap()), (pt(4.0), pt(1.0), pt(1.0), pt(3.0)));
    assert_eq!(kids[1].geom.preset_name(), Some("ellipse"));
    assert_ne!(g.id, kids[0].id);
    assert_ne!(g.id, kids[1].id);
    assert_ne!(kids[0].id, kids[1].id);
}

#[test]
fn nested_groups_nest() {
    let page = format!(
        r#"<draw:g draw:name="Outer">{}<draw:g draw:name="Inner">{}</draw:g></draw:g>"#,
        rect("A", 1.0, 1.0, 1.0, 1.0),
        rect("C", 3.0, 2.0, 2.0, 2.0)
    );
    let p = open(&page);
    let shapes = &p.slides[0].shapes;
    assert_eq!(names(shapes), ["Outer"], "flattened: {:?}", names(shapes));
    let (kids, child) = group(&shapes[0]);
    assert_eq!(bx(child), (pt(1.0), pt(1.0), pt(4.0), pt(3.0)));
    assert_eq!(names(kids), ["A", "Inner"]);
    let (inner, inner_child) = group(&kids[1]);
    assert_eq!(names(inner), ["C"]);
    assert_eq!(bx(kids[1].xfrm.as_ref().unwrap()), (pt(3.0), pt(2.0), pt(2.0), pt(2.0)));
    assert_eq!(bx(inner_child), (pt(3.0), pt(2.0), pt(2.0), pt(2.0)));
}

#[test]
fn a_group_keeps_its_place_in_the_stacking_order() {
    let page = format!(
        r#"{}<draw:g draw:name="G">{}{}</draw:g>{}"#,
        rect("R", 0.0, 0.0, 1.0, 1.0),
        rect("A", 1.0, 1.0, 1.0, 1.0),
        rect("B", 2.0, 2.0, 1.0, 1.0),
        rect("S", 3.0, 3.0, 1.0, 1.0)
    );
    let p = open(&page);
    let shapes = &p.slides[0].shapes;
    assert_eq!(names(shapes), ["R", "G", "S"]);
    assert_eq!(names(group(&shapes[1]).0), ["A", "B"]);
}

#[test]
fn a_group_with_nothing_drawable_is_dropped() {
    let page = format!(r#"<draw:g draw:name="Empty"><draw:g draw:name="AlsoEmpty"/></draw:g>{}"#, rect("R", 0.0, 0.0, 1.0, 1.0));
    let p = open(&page);
    assert_eq!(names(&p.slides[0].shapes), ["R"]);
}

#[test]
fn a_grouped_shape_keeps_its_rotation() {
    // Rotated 90° counter-clockwise (ODF radians) about its top-left corner: today's import gives a
    // 270° shape; grouping must not change the child's box or rotation.
    let rotated = r#"<draw:rect draw:name="T" svg:width="2in" svg:height="1in" draw:transform="rotate (1.5707963267948966) translate (1in 3in)"/>"#;
    let flat = open(rotated);
    let want = flat.slides[0].shapes[0].xfrm.expect("box");
    let page = format!(r#"<draw:g draw:name="G">{rotated}{}</draw:g>"#, rect("A", 0.0, 0.0, 1.0, 1.0));
    let p = open(&page);
    let shapes = &p.slides[0].shapes;
    assert_eq!(names(shapes), ["G"], "flattened: {:?}", names(shapes));
    let (kids, _) = group(&shapes[0]);
    let got = kids[0].xfrm.expect("box");
    assert_eq!((bx(&got), got.rot), (bx(&want), want.rot));
    assert_eq!(shapes[0].xfrm.expect("group box").rot, 0.0);
}
