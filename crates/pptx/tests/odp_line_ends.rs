//! OpenDocument (.odp): arrowheads (`draw:marker-start` / `draw:marker-end` naming a `draw:marker`,
//! ODF 1.3 Part 3 §16.39) open as the line's head and tail ends, dashed strokes (`draw:stroke-dash`)
//! open dashed, and both survive Save As .odp.

use std::io::{Cursor, Write};

use deckcraft_geom::Xfrm;
use deckcraft_model::style::{Dash, LineEnd};
use deckcraft_model::{ColorRef, Geom, LayoutType, Line, Presentation, Rgba, Shape, ShapeId, defaults};
use zip::write::SimpleFileOptions;

const NS: &str = r##"xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:style="urn:oasis:names:tc:opendocument:xmlns:style:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" xmlns:draw="urn:oasis:names:tc:opendocument:xmlns:drawing:1.0" xmlns:fo="urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0" xmlns:svg="urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0" xmlns:presentation="urn:oasis:names:tc:opendocument:xmlns:presentation:1.0" xmlns:xlink="http://www.w3.org/1999/xlink""##;

/// A marker definition with a plain triangle path.
fn marker(name: &str) -> String {
    format!(r#"<draw:marker draw:name="{name}" svg:viewBox="0 0 20 30" svg:d="M10 0l-10 30h20z"/>"#)
}

/// A one-slide .odp: `defs` go into styles.xml `office:styles`, `auto` into content.xml's automatic
/// styles, `page` onto the slide.
fn odp(defs: &str, auto: &str, page: &str) -> Vec<u8> {
    let styles = format!(r##"<?xml version="1.0"?><office:document-styles {NS}><office:styles>{defs}</office:styles></office:document-styles>"##);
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

/// A graphic style named `name` with the given `style:graphic-properties` attributes.
fn gstyle(name: &str, props: &str) -> String {
    format!(r#"<style:style style:name="{name}" style:family="graphic"><style:graphic-properties {props}/></style:style>"#)
}

fn line_el(name: &str, style: &str, y: f64) -> String {
    format!(r#"<draw:line draw:name="{name}" draw:style-name="{style}" svg:x1="1in" svg:y1="{y}in" svg:x2="5in" svg:y2="{y}in"/>"#)
}

fn open(defs: &str, auto: &str, page: &str) -> Presentation {
    deckcraft_pptx::import_odp(&odp(defs, auto, page)).expect("import")
}

fn line_of<'a>(p: &'a Presentation, name: &str) -> &'a Line {
    let s = p.slides[0].shapes.iter().find(|s| s.name == name).unwrap_or_else(|| panic!("no shape {name}"));
    s.line.as_ref().unwrap_or_else(|| panic!("{name} has no line"))
}

fn end(kind: &str, w: &str, len: &str) -> Option<LineEnd> {
    Some(LineEnd { kind: kind.into(), w: w.into(), len: len.into() })
}

fn preset(name: &str) -> Option<Dash> {
    Some(Dash::Preset { name: name.into() })
}

#[test]
fn our_own_marker_names_give_kind_and_length_and_the_width_ratio_gives_the_width() {
    let defs = format!("{}{}", marker("Line_end_triangle_sm"), marker("Line_end_oval_lg"));
    // Stroke 2 pt: start marker 6 pt wide (ratio 3 -> med), end marker 10 pt (ratio 5 -> lg).
    let auto = gstyle(
        "gr1",
        r##"draw:stroke="solid" svg:stroke-color="#000000" svg:stroke-width="2pt" draw:marker-start="Line_end_triangle_sm" draw:marker-start-width="6pt" draw:marker-end="Line_end_oval_lg" draw:marker-end-width="10pt""##,
    );
    let p = open(&defs, &auto, &line_el("Arrow", "gr1", 1.0));
    let l = line_of(&p, "Arrow");
    assert_eq!(l.head, end("triangle", "med", "sm"), "marker-start is the head");
    assert_eq!(l.tail, end("oval", "lg", "lg"), "marker-end is the tail");
}

#[test]
fn foreign_marker_names_map_by_their_words() {
    let defs = ["Circle", "Diamond", "Arrow", "Squiggle", "Line Arrow", "Arrow concave"].map(marker).concat();
    // Stroke 1 pt, start marker 2 pt (ratio 2 -> sm), end marker with no width (-> med).
    let style = |n: &str, a: &str, b: &str| {
        gstyle(
            n,
            &format!(r#"draw:stroke="solid" svg:stroke-width="1pt" draw:marker-start="{a}" draw:marker-start-width="2pt" draw:marker-end="{b}""#),
        )
    };
    let auto = [style("gr1", "Circle", "Diamond"), style("gr2", "Arrow", "Squiggle"), style("gr3", "Line Arrow", "Arrow concave")].concat();
    let page = [line_el("A", "gr1", 1.0), line_el("B", "gr2", 2.0), line_el("C", "gr3", 3.0)].concat();
    let p = open(&defs, &auto, &page);
    assert_eq!((line_of(&p, "A").head.clone(), line_of(&p, "A").tail.clone()), (end("oval", "sm", "med"), end("diamond", "med", "med")));
    assert_eq!((line_of(&p, "B").head.clone(), line_of(&p, "B").tail.clone()), (end("triangle", "sm", "med"), end("triangle", "med", "med")));
    assert_eq!((line_of(&p, "C").head.clone(), line_of(&p, "C").tail.clone()), (end("arrow", "sm", "med"), end("stealth", "med", "med")));
}

#[test]
fn an_undefined_marker_or_none_gives_no_end() {
    let auto = [
        gstyle("gr1", r#"draw:stroke="solid" svg:stroke-width="1pt" draw:marker-start="Nowhere""#),
        gstyle("gr2", r#"draw:stroke="solid" svg:stroke-width="1pt""#),
    ]
    .concat();
    let p = open("", &auto, &[line_el("A", "gr1", 1.0), line_el("B", "gr2", 2.0)].concat());
    assert_eq!((line_of(&p, "A").head.clone(), line_of(&p, "A").tail.clone()), (None, None));
    assert_eq!((line_of(&p, "B").head.clone(), line_of(&p, "B").tail.clone()), (None, None));
    assert_eq!(line_of(&p, "B").dash, None);
}

#[test]
fn dashed_strokes_open_dashed() {
    let defs = concat!(
        r#"<draw:stroke-dash draw:name="D1" draw:style="rect" draw:dots1="1" draw:dots1-length="400%" draw:distance="300%"/>"#,
        r#"<draw:stroke-dash draw:name="D2" draw:style="rect" draw:dots1="1" draw:dots1-length="800%" draw:dots2="2" draw:dots2-length="100%" draw:distance="300%"/>"#,
        r#"<draw:stroke-dash draw:name="D3" draw:style="rect" draw:dots1="1" draw:dots1-length="6pt" draw:distance="2pt"/>"#,
        r#"<draw:stroke-dash draw:name="D4" draw:style="rect" draw:dots1="2" draw:distance="100%"/>"#,
    );
    let style = |n: &str, d: &str| gstyle(n, &format!(r#"draw:stroke="dash" draw:stroke-dash="{d}" svg:stroke-width="2pt""#));
    let auto = [style("gr1", "D1"), style("gr2", "D2"), style("gr3", "D3"), style("gr4", "D4"), style("gr5", "Missing")].concat();
    let page = (1..=5).map(|i| line_el(&format!("L{i}"), &format!("gr{i}"), i as f64)).collect::<String>();
    let p = open(defs, &auto, &page);
    assert_eq!(line_of(&p, "L1").dash, preset("dash"));
    assert_eq!(line_of(&p, "L2").dash, preset("lgDashDotDot"));
    // 6 pt dash, 2 pt gap on a 2 pt line: 3 and 1 line widths.
    assert_eq!(line_of(&p, "L3").dash, Some(Dash::Custom { pattern: vec![(3.0, 1.0)] }));
    // Two dots with no length: one line width each, gap one width.
    assert_eq!(line_of(&p, "L4").dash, Some(Dash::Custom { pattern: vec![(1.0, 1.0), (1.0, 1.0)] }));
    assert_eq!(line_of(&p, "L5").dash, preset("dash"));
}

#[test]
fn arrowheads_and_dashes_survive_save_as_odp() {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let mut slide = defaults::new_slide(&mut p, layout).expect("slide");
    let mut add = |p: &mut Presentation, name: &str, y: f64, head: Option<LineEnd>, tail: Option<LineEnd>, dash: Option<Dash>| {
        let id = ShapeId(p.alloc_id().expect("id"));
        let mut line = Line::solid(ColorRef::rgb(Rgba::rgb(0, 0, 0)), 2.0);
        (line.head, line.tail, line.dash) = (head, tail, dash);
        slide.shapes.push(Shape {
            id,
            name: name.into(),
            xfrm: Some(Xfrm { x: 72.0, y, w: 288.0, h: 0.0, ..Default::default() }),
            geom: Geom::preset("line"),
            line: Some(line),
            ..Default::default()
        });
    };
    add(&mut p, "One", 72.0, end("triangle", "sm", "sm"), end("stealth", "lg", "lg"), preset("dashDot"));
    add(&mut p, "Two", 144.0, end("diamond", "med", "lg"), end("arrow", "lg", "med"), None);
    add(&mut p, "Three", 216.0, None, end("oval", "med", "med"), preset("sysDot"));
    p.slides.push(std::sync::Arc::new(slide));

    let bytes = deckcraft_pptx::odp_write::export_odp(&p).expect("export");
    let back = deckcraft_pptx::import_odp(&bytes).expect("import");
    let one = line_of(&back, "One");
    assert_eq!((one.head.clone(), one.tail.clone(), one.dash.clone()), (end("triangle", "sm", "sm"), end("stealth", "lg", "lg"), preset("dashDot")));
    let two = line_of(&back, "Two");
    assert_eq!((two.head.clone(), two.tail.clone()), (end("diamond", "med", "lg"), end("arrow", "lg", "med")));
    let three = line_of(&back, "Three");
    assert_eq!((three.head.clone(), three.tail.clone(), three.dash.clone()), (None, end("oval", "med", "med"), preset("sysDot")));
}
