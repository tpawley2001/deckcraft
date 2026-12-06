//! OpenDocument (.odp): fill transparency (`draw:opacity`, ODF 1.3 Part 3 §20.105), line transparency
//! (`svg:stroke-opacity`, §20.395), line caps (`svg:stroke-linecap`, §20.394) and joins
//! (`draw:stroke-linejoin`, §20.163) open from .odp, and survive Save As .odp -> reopen.

use std::io::{Cursor, Write};

use deckcraft_color::ColorTransform;
use deckcraft_geom::Xfrm;
use deckcraft_model::style::{ColorBase, LineCap, LineJoin};
use deckcraft_model::{ColorRef, Fill, LayoutType, Line, Presentation, Rgba, Shape, ShapeId, defaults};
use zip::write::SimpleFileOptions;

const NS: &str = r##"xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:style="urn:oasis:names:tc:opendocument:xmlns:style:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" xmlns:draw="urn:oasis:names:tc:opendocument:xmlns:drawing:1.0" xmlns:fo="urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0" xmlns:svg="urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0" xmlns:presentation="urn:oasis:names:tc:opendocument:xmlns:presentation:1.0" xmlns:xlink="http://www.w3.org/1999/xlink""##;

fn odp(props: &str) -> Vec<u8> {
    let content = format!(
        r##"<?xml version="1.0"?><office:document-content {NS}><office:automatic-styles><style:style style:name="gr1" style:family="graphic"><style:graphic-properties {props}/></style:style></office:automatic-styles><office:body><office:presentation><draw:page draw:name="One"><draw:rect draw:name="Box" draw:style-name="gr1" svg:x="1cm" svg:y="1cm" svg:width="4cm" svg:height="2cm"/></draw:page></office:presentation></office:body></office:document-content>"##
    );
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let stored = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    z.start_file("mimetype", stored).expect("start");
    z.write_all(b"application/vnd.oasis.opendocument.presentation").expect("write");
    z.start_file("content.xml", stored).expect("start");
    z.write_all(content.as_bytes()).expect("write");
    z.finish().expect("finish").into_inner()
}

fn the_box(p: &Presentation) -> &Shape {
    p.slides[0].shapes.iter().find(|s| s.name == "Box").expect("the Box shape")
}

/// Effective opacity 0..1 of a colour (transform alpha times the RGB's own alpha).
fn opacity(c: &ColorRef) -> f64 {
    let a = match c.base {
        ColorBase::Rgb { rgb } => f64::from(rgb.a) / 255.0,
        _ => 1.0,
    };
    c.alpha() * a
}

fn fill_opacity(s: &Shape) -> f64 {
    match &s.fill {
        Some(Fill::Solid { color }) => opacity(color),
        other => panic!("a solid fill, got {other:?}"),
    }
}

fn line_opacity(s: &Shape) -> f64 {
    match s.line.as_ref().and_then(|l| l.fill.as_ref()) {
        Some(Fill::Solid { color }) => opacity(color),
        other => panic!("a solid line, got {other:?}"),
    }
}

#[test]
fn opacity_caps_and_joins_open_from_odp() {
    let p = deckcraft_pptx::import_odp(&odp(
        r##"draw:fill="solid" draw:fill-color="#ff0000" draw:opacity="25%" draw:stroke="solid" svg:stroke-color="#0000ff" svg:stroke-width="0.1cm" svg:stroke-opacity="50%" svg:stroke-linecap="square" draw:stroke-linejoin="miter""##,
    ))
    .expect("import");
    let s = the_box(&p);
    assert!((fill_opacity(s) - 0.25).abs() < 0.01, "fill opacity {}", fill_opacity(s));
    assert!((line_opacity(s) - 0.50).abs() < 0.01, "line opacity {}", line_opacity(s));
    let line = s.line.as_ref().expect("line");
    assert_eq!(line.cap, Some(LineCap::Square));
    assert_eq!(line.join, Some(LineJoin::Miter));
}

#[test]
fn butt_caps_and_bevel_joins_map_and_opaque_stays_opaque() {
    let p = deckcraft_pptx::import_odp(&odp(
        r##"draw:fill="solid" draw:fill-color="#00ff00" draw:stroke="solid" svg:stroke-color="#000000" svg:stroke-width="0.05cm" svg:stroke-linecap="butt" draw:stroke-linejoin="bevel""##,
    ))
    .expect("import");
    let s = the_box(&p);
    assert!((fill_opacity(s) - 1.0).abs() < 1e-9, "no draw:opacity -> opaque");
    assert!((line_opacity(s) - 1.0).abs() < 1e-9);
    let line = s.line.as_ref().expect("line");
    assert_eq!(line.cap, Some(LineCap::Flat));
    assert_eq!(line.join, Some(LineJoin::Bevel));
}

#[test]
fn no_cap_or_join_attributes_leave_them_unset() {
    let p = deckcraft_pptx::import_odp(&odp(
        r##"draw:fill="solid" draw:fill-color="#00ff00" draw:stroke="solid" svg:stroke-color="#000000" svg:stroke-width="0.05cm""##,
    ))
    .expect("import");
    let line = the_box(&p).line.clone().expect("line");
    assert_eq!((line.cap, line.join), (None, None));
}

fn deck() -> Presentation {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let mut slide = defaults::new_slide(&mut p, layout).expect("slide");
    let id = ShapeId(p.alloc_id().expect("id"));
    let mut rect =
        Shape { id, name: "Box".into(), xfrm: Some(Xfrm { x: 100.0, y: 100.0, w: 200.0, h: 100.0, ..Default::default() }), ..Default::default() };
    rect.fill = Some(Fill::Solid { color: ColorRef::rgb(Rgba::rgb(0x2e, 0x6f, 0xd8)).with(ColorTransform::Alpha(40_000)) });
    let mut line = Line::solid(ColorRef::rgb(Rgba::rgb(0x10, 0x20, 0x30)).with(ColorTransform::Alpha(60_000)), 3.0);
    line.cap = Some(LineCap::Round);
    line.join = Some(LineJoin::Bevel);
    rect.line = Some(line);
    slide.shapes.push(rect);
    p.slides.push(slide.into());
    p
}

#[test]
fn transparency_caps_and_joins_survive_save_as_odp() {
    let bytes = deckcraft_pptx::odp_write::export_odp(&deck()).expect("export");
    let back = deckcraft_pptx::import_odp(&bytes).expect("reopen");
    let s = the_box(&back);
    assert!((fill_opacity(s) - 0.40).abs() < 0.01, "fill opacity {}", fill_opacity(s));
    assert!((line_opacity(s) - 0.60).abs() < 0.01, "line opacity {}", line_opacity(s));
    let line = s.line.as_ref().expect("line");
    assert_eq!(line.cap, Some(LineCap::Round));
    assert_eq!(line.join, Some(LineJoin::Bevel));
}
