//! OpenDocument (.odp) export: a deck built in code is written as an ODF package that our own
//! importer reads back with its slides, text, table cells, notes and transitions.

use std::io::Read;
use std::sync::Arc;

use deckcraft_geom::Xfrm;
use deckcraft_model::anim::Transition;
use deckcraft_model::style::PictureFill;
use deckcraft_model::table::Table;
use deckcraft_model::text::{Paragraph, Run, TextBody};
use deckcraft_model::{ColorRef, Fill, LayoutType, Presentation, Rgba, Shape, ShapeId, ShapeKind, Slide, defaults};

const MIMETYPE: &str = "application/vnd.oasis.opendocument.presentation";

const PNG: &[u8] = &[
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01,
    0x08, 0x06, 0x00, 0x00, 0x00, 0x1f, 0x15, 0xc4, 0x89, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0xf8, 0xcf, 0xc0, 0xf0,
    0x1f, 0x00, 0x05, 0x00, 0x01, 0xff, 0x89, 0x99, 0x3d, 0x1d, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
];

fn shape(p: &mut Presentation, name: &str, x: f64, y: f64, w: f64, h: f64) -> Shape {
    let id = ShapeId(p.alloc_id().expect("id"));
    Shape { id, name: name.into(), xfrm: Some(Xfrm { x, y, w, h, ..Default::default() }), ..Default::default() }
}

fn blank_slide(p: &mut Presentation) -> Slide {
    let layout = defaults::layout_of_kind(p, LayoutType::Blank).unwrap_or_default();
    defaults::new_slide(p, layout).expect("slide")
}

fn deck() -> Presentation {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();

    let mut one = blank_slide(&mut p);
    let mut title = shape(&mut p, "Title", 40.0, 30.0, 600.0, 60.0);
    title.text_box = true;
    title.text = Some(TextBody::from_text("Quarterly review"));
    one.shapes.push(title);

    let mut body = shape(&mut p, "Body", 40.0, 100.0, 600.0, 120.0);
    body.text_box = true;
    let mut para = Paragraph::new("Revenue ");
    let mut bold = Run::new("up 12%");
    bold.props.bold = Some(true);
    para.runs.push(bold);
    body.text = Some(TextBody { paragraphs: vec![para, Paragraph::new("Hiring on track")], ..Default::default() });
    one.shapes.push(body);

    let mut rect = shape(&mut p, "Box", 500.0, 300.0, 120.0, 80.0);
    rect.fill = Some(Fill::Solid { color: ColorRef::rgb(Rgba::rgb(0x2e, 0x6f, 0xd8)) });
    one.shapes.push(rect);

    let mut table = Table::new(2, 2, 300.0, 30.0);
    for (r, c, t) in [(0, 0, "a1"), (0, 1, "b1"), (1, 0, "a2"), (1, 1, "b2")] {
        if let Some(cell) = table.rows.get_mut(r).and_then(|row| row.cells.get_mut(c)) {
            cell.text = TextBody::from_text(t);
        }
    }
    let mut frame = shape(&mut p, "Table", 40.0, 240.0, 300.0, 60.0);
    frame.kind = ShapeKind::Table(table);
    one.shapes.push(frame);

    let media = p.add_media("dot.png", "image/png", PNG.to_vec()).expect("media");
    let mut pic = shape(&mut p, "Picture", 700.0, 40.0, 100.0, 100.0);
    pic.kind = ShapeKind::Picture { fill: PictureFill { media, ..Default::default() } };
    one.shapes.push(pic);

    one.notes = TextBody::from_text("Mention the Berlin office");
    one.transition = Some(Transition { kind: "fade".into(), duration_ms: 700, ..Default::default() });
    p.slides.push(Arc::new(one));

    let mut two = blank_slide(&mut p);
    let mut closing = shape(&mut p, "Closing", 40.0, 30.0, 600.0, 60.0);
    closing.text_box = true;
    closing.text = Some(TextBody::from_text("Thank you"));
    two.shapes.push(closing);
    p.slides.push(Arc::new(two));
    p
}

fn texts(s: &Slide) -> Vec<String> {
    s.shapes.iter().filter_map(|sh| sh.text.as_ref()).map(TextBody::text).filter(|t| !t.is_empty()).collect()
}

#[test]
fn writes_a_package_our_importer_reads_back() {
    let p = deck();
    let bytes = deckcraft_pptx::odp_write::export_odp(&p).expect("export");
    assert!(deckcraft_pptx::sniff_odp(&bytes));

    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(&bytes)).expect("zip");
    let mut first = zip.by_index(0).expect("first entry");
    assert_eq!(first.name(), "mimetype");
    assert_eq!(first.compression(), zip::CompressionMethod::Stored, "the mimetype entry is stored");
    let mut mime = String::new();
    first.read_to_string(&mut mime).expect("mimetype");
    assert_eq!(mime, MIMETYPE);
    drop(first);

    let back = deckcraft_pptx::import_odp(&bytes).expect("import");
    assert_eq!(back.slides.len(), p.slides.len());
    for (was, now) in p.slides.iter().zip(&back.slides) {
        for t in texts(was) {
            assert!(texts(now).contains(&t), "{t:?} is kept: {:?}", texts(now));
        }
    }

    let one = &back.slides[0];
    let bold = one
        .shapes
        .iter()
        .filter_map(|sh| sh.text.as_ref())
        .flat_map(|b| &b.paragraphs)
        .flat_map(|para| &para.runs)
        .find(|r| r.text.contains("12%"))
        .expect("bold run");
    assert_eq!(bold.props.bold, Some(true), "the bold run stays bold");

    let table = one
        .shapes
        .iter()
        .find_map(|sh| match &sh.kind {
            ShapeKind::Table(t) => Some(t),
            _ => None,
        })
        .expect("table");
    let cells: Vec<String> = table.rows.iter().flat_map(|r| &r.cells).map(|c| c.text.text()).collect();
    assert_eq!(cells, ["a1", "b1", "a2", "b2"]);

    assert!(one.shapes.iter().any(|sh| matches!(sh.kind, ShapeKind::Picture { .. })), "the picture is kept");
    assert!(one.shapes.iter().any(|sh| matches!(sh.fill, Some(Fill::Solid { .. })) && sh.text.is_none()), "the filled rectangle is kept");
    assert_eq!(one.notes.text(), "Mention the Berlin office");
    assert_eq!(one.transition.as_ref().map(|t| t.kind.as_str()), Some("fade"));
    assert!(back.slides[1].transition.as_ref().is_none_or(|t| t.kind == "none"), "the second slide has no transition");
}

#[test]
fn an_empty_deck_writes_and_reads_back() {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let bytes = deckcraft_pptx::odp_write::export_odp(&p).expect("export");
    assert!(deckcraft_pptx::sniff_odp(&bytes));
    let back = deckcraft_pptx::import_odp(&bytes).expect("import");
    // The importer opens a package without pages as one blank slide, as it does any empty deck.
    assert!(back.slides.iter().all(|s| texts(s).is_empty()), "nothing is invented");
}
