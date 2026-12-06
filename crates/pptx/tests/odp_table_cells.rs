//! OpenDocument (.odp) import: a table cell's borders (`fo:border`, `fo:border-left/right/top/bottom`,
//! ODF 1.3 Part 3 §20.183-187) and padding (`fo:padding*`, §20.218-222) open as the cell's borders and
//! margins, and survive Save As .odp -> reopen.

use std::io::{Cursor, Write};

use deckcraft_model::style::{ColorBase, Dash, Fill, Line};
use deckcraft_model::table::Table;
use deckcraft_model::{Presentation, Rgba, ShapeKind};
use zip::write::SimpleFileOptions;

const NS: &str = r##"xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:style="urn:oasis:names:tc:opendocument:xmlns:style:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" xmlns:draw="urn:oasis:names:tc:opendocument:xmlns:drawing:1.0" xmlns:fo="urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0" xmlns:svg="urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0" xmlns:table="urn:oasis:names:tc:opendocument:xmlns:table:1.0" xmlns:presentation="urn:oasis:names:tc:opendocument:xmlns:presentation:1.0" xmlns:xlink="http://www.w3.org/1999/xlink""##;

const CM: f64 = 72.0 / 2.54;

/// A one-slide .odp with a 1x3 table: cell A uses style `ceA`, cell B `ceB`, cell C has no style.
fn odp(style_a: &str, style_b: &str) -> Vec<u8> {
    let content = format!(
        r##"<?xml version="1.0"?><office:document-content {NS}><office:automatic-styles><style:style style:name="ceA" style:family="table-cell">{style_a}</style:style><style:style style:name="ceB" style:family="table-cell">{style_b}</style:style></office:automatic-styles><office:body><office:presentation><draw:page draw:name="One"><draw:frame draw:name="T" svg:x="1cm" svg:y="1cm" svg:width="12cm" svg:height="2cm"><table:table><table:table-column table:number-columns-repeated="3"/><table:table-row><table:table-cell table:style-name="ceA"><text:p>A</text:p></table:table-cell><table:table-cell table:style-name="ceB"><text:p>B</text:p></table:table-cell><table:table-cell><text:p>C</text:p></table:table-cell></table:table-row></table:table></draw:frame></draw:page></office:presentation></office:body></office:document-content>"##
    );
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let stored = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    z.start_file("mimetype", stored).expect("start");
    z.write_all(b"application/vnd.oasis.opendocument.presentation").expect("write");
    z.start_file("content.xml", stored).expect("start");
    z.write_all(content.as_bytes()).expect("write");
    z.finish().expect("finish").into_inner()
}

fn table(p: &Presentation) -> &Table {
    p.slides[0]
        .shapes
        .iter()
        .find_map(|s| match &s.kind {
            ShapeKind::Table(t) => Some(t),
            _ => None,
        })
        .expect("a table")
}

const A: &str = r##"<style:graphic-properties fo:padding="0.2cm" fo:padding-left="0.5cm"/><style:paragraph-properties fo:border="0.1cm solid #ff0000" fo:border-top="2pt dashed #00ff00" fo:border-bottom="none"/>"##;
const B: &str = r##"<style:table-cell-properties fo:border-left="#0000ff 0.05cm dotted"/>"##;

fn solid_rgb(l: &Line) -> Rgba {
    match &l.fill {
        Some(Fill::Solid { color }) => match color.base {
            ColorBase::Rgb { rgb } => rgb,
            ref other => panic!("border colour read as RGB, got {other:?}"),
        },
        other => panic!("a solid border, got {other:?}"),
    }
}

fn is_none_line(l: &Line) -> bool {
    matches!(l.fill, Some(Fill::None)) || l.width == Some(0.0)
}

fn near(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn border_shorthand_and_side_overrides_open_as_cell_borders() {
    let p = deckcraft_pptx::import_odp(&odp(A, B)).expect("import");
    let t = table(&p);
    let [l, r, top, b] = &t.rows[0].cells[0].borders;
    let (l, r, top, b) = (l.as_ref().expect("left"), r.as_ref().expect("right"), top.as_ref().expect("top"), b.as_ref().expect("bottom"));
    // fo:border="0.1cm solid #ff0000" applies to left and right.
    for (side, line) in [("left", l), ("right", r)] {
        assert_eq!(solid_rgb(line), Rgba::rgb(255, 0, 0), "{side} colour");
        assert!(near(line.width.unwrap_or(0.0), 0.1 * CM, 0.01), "{side} width {:?}", line.width);
        assert!(line.dash.is_none(), "{side} is solid: {:?}", line.dash);
    }
    // fo:border-top overrides the shorthand: 2 pt dashed green.
    assert_eq!(solid_rgb(top), Rgba::rgb(0, 255, 0));
    assert!(near(top.width.unwrap_or(0.0), 2.0, 0.01), "top width {:?}", top.width);
    assert!(matches!(&top.dash, Some(Dash::Preset { name }) if name == "dash"), "top dash {:?}", top.dash);
    // fo:border-bottom="none": explicitly no border.
    assert!(is_none_line(b), "bottom is explicitly none: {b:?}");
}

#[test]
fn border_tokens_open_in_any_order() {
    let p = deckcraft_pptx::import_odp(&odp(A, B)).expect("import");
    let cell = &table(&p).rows[0].cells[1];
    let l = cell.borders[0].as_ref().expect("left border of cell B");
    assert_eq!(solid_rgb(l), Rgba::rgb(0, 0, 255));
    assert!(near(l.width.unwrap_or(0.0), 0.05 * CM, 0.01), "width {:?}", l.width);
    assert!(matches!(&l.dash, Some(Dash::Preset { name }) if name == "sysDot"), "dotted -> sysDot, got {:?}", l.dash);
    // Only the left side is set on cell B.
    assert!(cell.borders[1..].iter().all(Option::is_none), "{:?}", &cell.borders[1..]);
}

#[test]
fn padding_shorthand_and_side_open_as_cell_margins() {
    let p = deckcraft_pptx::import_odp(&odp(A, B)).expect("import");
    let m = table(&p).rows[0].cells[0].margins.expect("cell A margins");
    let want = [0.5 * CM, 0.2 * CM, 0.2 * CM, 0.2 * CM];
    for (k, (got, want)) in m.iter().zip(want).enumerate() {
        assert!(near(*got, want, 0.01), "margin {k}: {got} vs {want}");
    }
}

#[test]
fn a_cell_without_border_or_padding_keeps_the_table_style() {
    let p = deckcraft_pptx::import_odp(&odp(A, B)).expect("import");
    let t = table(&p);
    let c = &t.rows[0].cells[2];
    assert!(c.borders.iter().all(Option::is_none), "{:?}", c.borders);
    assert!(c.margins.is_none(), "{:?}", c.margins);
    // Cell B has a border but no padding.
    assert!(t.rows[0].cells[1].margins.is_none());
}

#[test]
fn borders_and_margins_survive_save_as_odp() {
    let p = deckcraft_pptx::import_odp(&odp(A, B)).expect("import");
    let bytes = deckcraft_pptx::odp_write::export_odp(&p).expect("export");
    let back = deckcraft_pptx::import_odp(&bytes).expect("reopen");
    let cell = &table(&back).rows[0].cells[0];
    let l = cell.borders[0].as_ref().expect("left");
    assert_eq!(solid_rgb(l), Rgba::rgb(255, 0, 0));
    assert!(near(l.width.unwrap_or(0.0), 0.1 * CM, 0.03), "width {:?}", l.width);
    let top = cell.borders[2].as_ref().expect("top");
    assert_eq!(solid_rgb(top), Rgba::rgb(0, 255, 0));
    let m = cell.margins.expect("margins");
    assert!(near(m[0], 0.5 * CM, 0.03) && near(m[2], 0.2 * CM, 0.03), "{m:?}");
}
