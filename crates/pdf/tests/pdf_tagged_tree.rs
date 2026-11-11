//! The structure tree of a tagged PDF export (ISO 32000-1 §14.7, §14.8): one section per slide,
//! the title as `H1`, body paragraphs as `P`, bulleted ones as `L` > `LI` > (`Lbl`, `LBody`),
//! tables as `Table` > `TR` > `TH`/`TD`, pictures as `Figure` with their alt text, hyperlinked text
//! as `Link` holding its link annotation (§14.7.4.3); none of it with tagging off.

use std::sync::Arc;

use deckcraft_model::table::{Cell, Table};
use deckcraft_model::text::{Action, Bullet, Hyperlink, Paragraph, Run, TextBody};
use deckcraft_model::{PhType, Placeholder, Presentation, Shape, ShapeId, ShapeKind, Slide, Xfrm};
use deckcraft_pdf::{PageLayout, PdfOptions, export};
use hayro_syntax::object::{Dict, Name, Object, String as PdfString};

fn ph(kind: PhType, idx: u32, text: &str) -> Shape {
    Shape { ph: Some(Placeholder { kind, idx, ..Default::default() }), text: Some(TextBody::from_text(text)), ..Default::default() }
}

fn deck(n: usize) -> Presentation {
    let mut p = Presentation::default();
    let first = p.slides[0].clone();
    p.slides = vec![first; n];
    for s in p.slides.iter_mut() {
        Arc::make_mut(s).shapes.clear();
    }
    p
}

fn shapes(p: &mut Presentation, i: usize) -> &mut Vec<Shape> {
    let s: &mut Slide = Arc::make_mut(&mut p.slides[i]);
    &mut s.shapes
}

/// A body text box whose paragraphs have no bullets.
fn plain_box(id: u32, text: &str) -> Shape {
    Shape {
        id: ShapeId(id),
        xfrm: Some(Xfrm::new(60.0, 300.0, 600.0, 150.0)),
        text_box: true,
        text: Some(TextBody::from_text(text)),
        ..Default::default()
    }
}

/// One element of the structure tree: its type, `/Alt`, and children (`#` for marked content,
/// `OBJR` for an annotation).
#[derive(Debug)]
struct El {
    s: String,
    alt: Option<String>,
    kids: Vec<El>,
}

impl El {
    fn all<'a>(&'a self, s: &str, out: &mut Vec<&'a El>) {
        if self.s == s {
            out.push(self);
        }
        for k in &self.kids {
            k.all(s, out);
        }
    }
    fn find(&self, s: &str) -> Vec<&El> {
        let mut out = Vec::new();
        self.all(s, &mut out);
        out
    }
    fn names(&self) -> Vec<&str> {
        self.kids.iter().map(|k| k.s.as_str()).collect()
    }
}

fn text(s: PdfString<'_>) -> String {
    let b = s.as_bytes().to_vec();
    if b.starts_with(&[0xFE, 0xFF]) {
        let u: Vec<u16> = b[2..].chunks(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
        String::from_utf16_lossy(&u)
    } else {
        b.iter().map(|&c| c as char).collect()
    }
}

fn kid(o: Object<'_>, depth: usize) -> Option<El> {
    match o {
        Object::Number(_) => Some(El { s: "#".into(), alt: None, kids: Vec::new() }),
        Object::Dict(d) => element(&d, depth),
        _ => None,
    }
}

fn element(d: &Dict<'_>, depth: usize) -> Option<El> {
    assert!(depth < 64, "structure too deep");
    let ty = d.get::<Name<'_>>(b"Type").map(|n| n.as_str().to_string());
    if ty.as_deref() == Some("OBJR") {
        return Some(El { s: "OBJR".into(), alt: None, kids: Vec::new() });
    }
    if ty.as_deref() == Some("MCR") {
        return Some(El { s: "#".into(), alt: None, kids: Vec::new() });
    }
    let s = d.get::<Name<'_>>(b"S").map(|n| n.as_str().to_string()).unwrap_or_default();
    let alt = d.get::<PdfString<'_>>(b"Alt").map(text);
    let mut kids = Vec::new();
    match d.get::<Object<'_>>(b"K") {
        Some(Object::Array(a)) => kids.extend(a.iter::<Object<'_>>().filter_map(|o| kid(o, depth + 1))),
        Some(o) => kids.extend(kid(o, depth + 1)),
        None => {}
    }
    Some(El { s, alt, kids })
}

/// (MarkInfo /Marked, the structure tree's `Document` element).
fn tree(bytes: Vec<u8>) -> (bool, Option<El>) {
    let pdf = hayro_syntax::Pdf::new(bytes).unwrap();
    let catalog = pdf.xref().get::<Dict<'_>>(pdf.xref().root_id()).unwrap();
    let marked = catalog.get::<Dict<'_>>(b"MarkInfo").and_then(|m| m.get::<bool>(b"Marked")).unwrap_or(false);
    let root = catalog.get::<Dict<'_>>(b"StructTreeRoot").map(|r| {
        let mut top = element(&r, 0).unwrap();
        assert_eq!(top.kids.len(), 1, "one Document element");
        top.kids.remove(0)
    });
    (marked, root)
}

/// A body placeholder whose paragraphs are bulleted.
fn bulleted(text: &str) -> Shape {
    let mut s = ph(PhType::Body, 1, text);
    if let Some(body) = s.text.as_mut() {
        for p in &mut body.paragraphs {
            p.props.bullet = Some(Bullet::Char { char: "\u{2022}".into() });
            p.props.margin_left = Some(36.0);
            p.props.indent = Some(-18.0);
        }
    }
    s
}

fn titled_and_bulleted() -> Presentation {
    let mut p = deck(2);
    for (i, t) in ["Quarterly Review", "Agenda"].into_iter().enumerate() {
        *shapes(&mut p, i) = vec![ph(PhType::Title, 0, t), bulleted("First point\nSecond point\nThird point")];
    }
    shapes(&mut p, 1).push(plain_box(50, "A plain paragraph\nAnother one"));
    p
}

#[test]
fn slides_titles_paragraphs_and_lists_are_tagged() {
    for vector in [true, false] {
        let (marked, doc) = tree(export(&titled_and_bulleted(), &PdfOptions { vector, ..Default::default() }).unwrap());
        assert!(marked);
        let doc = doc.expect("structure tree");
        assert_eq!(doc.s, "Document");
        assert_eq!(doc.names(), ["Sect", "Sect"], "one section per slide (vector: {vector})");
        for slide in &doc.kids {
            let h1 = slide.find("H1");
            assert_eq!(h1.len(), 1, "one H1 per titled slide (vector: {vector}): {slide:#?}");
            assert!(!h1[0].kids.is_empty());
            let lists = slide.find("L");
            assert_eq!(lists.len(), 1, "the bulleted body is a list (vector: {vector}): {slide:#?}");
            let items = lists[0].find("LI");
            assert_eq!(items.len(), 3, "one LI per bulleted paragraph (vector: {vector})");
            for li in items {
                assert!(li.names().contains(&"LBody"), "{li:#?}");
                if vector {
                    assert_eq!(li.names(), ["Lbl", "LBody"], "the bullet is the label");
                }
            }
        }
        // The plain text box: a section of two paragraphs.
        let ps = doc.kids[1].find("P");
        assert_eq!(ps.len(), 2, "one P per paragraph (vector: {vector}): {:#?}", doc.kids[1]);
        assert_eq!(doc.kids[0].find("P").len(), 0);
    }
}

#[test]
fn untagged_export_has_neither_markinfo_nor_structure() {
    for vector in [true, false] {
        let (marked, doc) = tree(export(&titled_and_bulleted(), &PdfOptions { vector, tagged: false, ..Default::default() }).unwrap());
        assert!(!marked);
        assert!(doc.is_none());
    }
}

#[test]
fn tagged_is_the_default() {
    assert!(PdfOptions::default().tagged);
}

#[test]
fn tables_are_rows_of_header_and_data_cells() {
    let mut p = deck(1);
    let mut t = Table::new(3, 2, 400.0, 40.0);
    t.first_row = true;
    for r in 0..3 {
        for c in 0..2 {
            if let Some(cell) = t.cell_mut(r, c) {
                *cell = Cell::new(&format!("r{r}c{c}"));
            }
        }
    }
    shapes(&mut p, 0).push(Shape {
        id: ShapeId(10),
        xfrm: Some(Xfrm::new(50.0, 50.0, 400.0, 120.0)),
        kind: ShapeKind::Table(t.clone()),
        ..Default::default()
    });
    let (_, doc) = tree(export(&p, &PdfOptions::default()).unwrap());
    let doc = doc.unwrap();
    let tables = doc.find("Table");
    assert_eq!(tables.len(), 1, "{doc:#?}");
    assert_eq!(tables[0].names(), ["TR", "TR", "TR"]);
    assert_eq!(tables[0].kids[0].names(), ["TH", "TH"]);
    assert_eq!(tables[0].kids[1].names(), ["TD", "TD"]);
    assert_eq!(tables[0].kids[2].names(), ["TD", "TD"]);

    // Without the first-row option, every cell is a data cell.
    t.first_row = false;
    if let Some(ShapeKind::Table(own)) = shapes(&mut p, 0).first_mut().map(|s| &mut s.kind) {
        *own = t;
    }
    let (_, doc) = tree(export(&p, &PdfOptions::default()).unwrap());
    let doc = doc.unwrap();
    assert_eq!(doc.find("TH").len(), 0);
    assert_eq!(doc.find("TD").len(), 6);
}

fn picture(p: &mut Presentation, id: u32, descr: &str) -> Shape {
    let png = deckcraft_render::Image { width: 8, height: 8, pixels: vec![200; 8 * 8 * 4] }.to_png();
    let media = p.add_media(&format!("pic{id}.png"), "image/png", png).unwrap();
    Shape {
        id: ShapeId(id),
        xfrm: Some(Xfrm::new(100.0, 100.0, 160.0, 120.0)),
        kind: ShapeKind::Picture { fill: deckcraft_model::style::PictureFill { media, ..Default::default() } },
        descr: descr.into(),
        ..Default::default()
    }
}

#[test]
fn pictures_are_figures_with_their_alt_text() {
    let mut p = deck(1);
    let described = picture(&mut p, 20, "A red bicycle against a wall");
    let bare = picture(&mut p, 21, "");
    shapes(&mut p, 0).extend([described, bare]);
    let (_, doc) = tree(export(&p, &PdfOptions::default()).unwrap());
    let figures = doc.as_ref().unwrap().find("Figure");
    assert_eq!(figures.len(), 2, "{doc:#?}");
    assert_eq!(figures[0].alt.as_deref(), Some("A red bicycle against a wall"));
    assert_eq!(figures[1].alt, None, "no /Alt for a picture without alt text");
    assert!(figures.iter().all(|f| !f.kids.is_empty()));
}

fn link(url: &str) -> Hyperlink {
    Hyperlink {
        action: Action::Url { url: url.into() },
        tooltip: String::new(),
        highlight_click: false,
        sound: None,
        stop_sound: false,
        zoom_return: None,
        history: None,
        target_frame: None,
    }
}

#[test]
fn hyperlinked_text_is_a_link_with_its_annotation() {
    let mut p = deck(1);
    let mut body = TextBody::from_text("See ");
    let mut linked = Run::new("the report");
    linked.props.link = Some(link("https://example.org/report"));
    if let Some(para) = body.paragraphs.first_mut() {
        para.runs.push(linked);
        para.runs.push(Run::new(" for details."));
    }
    body.paragraphs.push(Paragraph::default());
    let mut tb = plain_box(30, "");
    tb.text = Some(body);
    shapes(&mut p, 0).push(tb);
    for vector in [true, false] {
        let (_, doc) = tree(export(&p, &PdfOptions { vector, ..Default::default() }).unwrap());
        let doc = doc.unwrap();
        let links = doc.find("Link");
        assert_eq!(links.len(), 1, "vector: {vector}: {doc:#?}");
        assert!(links[0].names().contains(&"OBJR"), "the link annotation (vector: {vector})");
        assert!(links[0].names().contains(&"#"), "the linked text (vector: {vector})");
        // Inside the paragraph that holds the text.
        assert_eq!(doc.find("P").iter().filter(|p| !p.find("Link").is_empty()).count(), 1);
    }
}

#[test]
fn notes_pages_tag_the_slide_as_a_figure_and_the_notes_as_paragraphs() {
    let mut p = titled_and_bulleted();
    Arc::make_mut(&mut p.slides[0]).notes = TextBody::from_text("Say hello\nThen begin");
    for layout in [PageLayout::Notes, PageLayout::Handouts { per_page: 2 }] {
        let (marked, doc) = tree(export(&p, &PdfOptions { layout, ..Default::default() }).unwrap());
        assert!(marked);
        let doc = doc.unwrap();
        let figures = doc.find("Figure");
        assert_eq!(figures.len(), 2, "{layout:?}: {doc:#?}");
        assert_eq!(figures[0].alt.as_deref(), Some("Quarterly Review"));
        if layout == PageLayout::Notes {
            // Page 1: the slide, then its notes.
            assert_eq!(doc.kids[0].s, "Figure", "{doc:#?}");
            assert_eq!(doc.kids[1].s, "Sect", "{doc:#?}");
            assert_eq!(doc.kids[1].names(), ["P", "P"]);
        }
    }
}
