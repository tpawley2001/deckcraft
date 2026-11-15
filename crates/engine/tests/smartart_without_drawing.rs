//! A SmartArt graphic whose file has no pre-drawn drawing part (no `ppt/diagrams/drawingN.xml`,
//! no `dsp:dataModelExt`): PowerPoint lays it out from its data model and draws it. Opening the
//! file draws it from its nodes with DeckCraft's own layout instead of leaving the frame blank.
//! The deck is built here: an organization chart saved by DeckCraft, then its drawing removed.

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_geom::Xfrm;
use deckcraft_model::{Diagram, DiagramNode, Shape, ShapeId, ShapeKind, defaults};

const TEXTS: [(&str, u8); 5] = [("Top", 0), ("Mid-Left", 1), ("Bottom-Left", 2), ("Mid-Right", 1), ("Bottom-Right", 2)];
const FRAME: (f64, f64, f64, f64) = (96.0, 150.0, 768.0, 324.0);

fn saved_org_chart() -> Vec<u8> {
    let mut p = defaults::new_presentation(None);
    let nodes: Vec<DiagramNode> = TEXTS
        .iter()
        .map(|(t, l)| DiagramNode { text: (*t).into(), level: *l, picture: None, assistant: false, title: String::new(), hier_branch: None })
        .collect();
    let d = Diagram { kind: "orgChart".into(), nodes, ..Default::default() };
    let area = Xfrm::new(FRAME.0, FRAME.1, FRAME.2, FRAME.3);
    let mut children = deckcraft_engine::cmd::smartart::layout(&d, area);
    for c in &mut children {
        c.id = ShapeId(p.alloc_id().expect("id"));
    }
    let g = Shape {
        id: ShapeId(p.alloc_id().expect("id")),
        name: "SmartArt".into(),
        xfrm: Some(area),
        kind: ShapeKind::Group { children, child: area },
        diagram: Some(d),
        ..Default::default()
    };
    let s = Arc::make_mut(&mut p.slides[0]);
    s.shapes.clear();
    s.shapes.push(g);
    deckcraft_pptx::export(&p).expect("export")
}

fn entries(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    (0..z.len())
        .map(|i| {
            let mut f = z.by_index(i).expect("entry");
            let mut d = vec![];
            f.read_to_end(&mut d).expect("read");
            (f.name().to_string(), d)
        })
        .collect()
}

fn zip_of(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let o = zip::write::SimpleFileOptions::default();
    for (name, data) in files {
        z.start_file(name.as_str(), o).expect("start");
        z.write_all(data).expect("write");
    }
    z.finish().expect("finish").into_inner()
}

/// Remove every element `<tag ...>...</tag>` or `<tag .../>` of `xml` whose text contains `needle`.
fn drop_elements(xml: &str, tag: &str, needle: &str) -> String {
    let mut out = String::new();
    let mut rest = xml;
    let open = format!("<{tag}");
    while let Some(at) = rest.find(&open) {
        let after = &rest[at..];
        // `<a:ext` must not match `<a:extLst`.
        if !matches!(after.as_bytes().get(open.len()), Some(b' ' | b'>' | b'/')) {
            out.push_str(&rest[..at + open.len()]);
            rest = &after[open.len()..];
            continue;
        }
        let head_end = after.find('>').expect("tag end");
        let end = if after[..head_end].ends_with('/') {
            head_end + 1
        } else {
            let close = format!("</{tag}>");
            after.find(&close).expect("close tag") + close.len()
        };
        let el = &after[..end];
        out.push_str(&rest[..at]);
        if !el.contains(needle) {
            out.push_str(el);
        }
        rest = &after[end..];
    }
    out.push_str(rest);
    out
}

/// The deck without its SmartArt drawing: the drawing parts, their relationships, their content
/// type overrides and the data model's link to them are gone.
fn without_drawing(bytes: &[u8]) -> Vec<u8> {
    let mut removed = 0;
    let mut out = vec![];
    for (name, data) in entries(bytes) {
        if name.starts_with("ppt/diagrams/drawing") {
            removed += 1;
            continue;
        }
        let data = if name.ends_with(".rels") || name == "[Content_Types].xml" || name.starts_with("ppt/diagrams/data") {
            let s = String::from_utf8(data).expect("utf8");
            let s = drop_elements(&s, "Relationship", "diagramDrawing");
            let s = drop_elements(&s, "Override", "/ppt/diagrams/drawing");
            let s = drop_elements(&s, "a:ext", "dataModelExt");
            s.into_bytes()
        } else {
            data
        };
        out.push((name, data));
    }
    assert!(removed > 0, "the saved deck had a drawing part to remove");
    zip_of(&out)
}

fn texts(s: &Shape, out: &mut Vec<String>) {
    if let Some(t) = &s.text {
        out.push(t.paragraphs.iter().flat_map(|p| p.runs.iter().map(|r| r.text.clone())).collect::<Vec<_>>().join(""));
    }
    if let ShapeKind::Group { children, .. } = &s.kind {
        for c in children {
            texts(c, out);
        }
    }
}

fn check_drawn(bytes: &[u8]) {
    let (p, _) = deckcraft_engine::cmd::file::open_checked("org.pptx", bytes).expect("open");
    let g = p.slides[0].shapes.iter().find(|s| s.diagram.is_some()).expect("a SmartArt group with its outline");
    assert_eq!(g.diagram.as_ref().map(|d| d.kind.as_str()), Some("orgChart"));
    let ShapeKind::Group { children, child } = &g.kind else { panic!("SmartArt is a group, got {:?}", g.kind) };
    assert!(children.len() >= TEXTS.len(), "one shape per node at least, got {}", children.len());
    let mut all = vec![];
    texts(g, &mut all);
    for (t, _) in TEXTS {
        assert!(all.iter().any(|s| s.trim() == t), "node {t:?} is drawn; texts {all:?}");
    }
    let tol = 0.5;
    for c in children {
        let x = c.xfrm.expect("child xfrm");
        assert!(
            x.x >= child.x - tol && x.y >= child.y - tol && x.x + x.w <= child.x + child.w + tol && x.y + x.h <= child.y + child.h + tol,
            "{:?} inside the frame {child:?}",
            x
        );
    }
}

#[test]
fn smartart_without_its_drawing_is_drawn_from_its_nodes() {
    check_drawn(&without_drawing(&saved_org_chart()));
}

#[test]
fn smartart_with_its_drawing_keeps_it() {
    // Guard: the file's own drawing is used as before.
    check_drawn(&saved_org_chart());
}
