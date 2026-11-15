//! An organization chart laid out from its outline (the file has no pre-drawn drawing part) draws every
//! node's text at ONE size, as PowerPoint does: orgChart1's layout constrains the primary font size of
//! all descendant nodes equal (`<dgm:constr type="primFontSz" for="des" ptType="node" op="equ"/>`,
//! ECMA-376 Part 1, 21.4.2.8). Measured from Microsoft 365 PowerPoint's PDF of such a deck: every node's
//! run is set at 15.96 pt (`Tf`; the 44 pt title is 44.04 in the same PDF, so 16 pt), "Top" as well as "Bottom-Right".

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_geom::Xfrm;
use deckcraft_model::text::AutoFit;
use deckcraft_model::{Diagram, DiagramNode, Shape, ShapeId, ShapeKind, defaults};

const TEXTS: [(&str, u8); 9] = [
    ("Top", 0),
    ("Mid-Left", 1),
    ("Bottom-Left", 2),
    ("Bottom-Left", 2),
    ("Mid-Right", 1),
    ("Bottom-Right", 2),
    ("Temp", 3),
    ("Assistant", 4),
    ("Bottom-Right", 2),
];
const FRAME: (f64, f64, f64, f64) = (36.0, 126.0, 648.0, 356.375);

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

/// (label, effective size = run size x stored shrink scale) of every node text shape.
fn node_sizes(s: &Shape, out: &mut Vec<(String, f64)>) {
    if let Some(t) = &s.text {
        let label: String = t.paragraphs.iter().flat_map(|p| p.runs.iter().map(|r| r.text.clone())).collect::<Vec<_>>().join("");
        let label = label.trim().to_string();
        if TEXTS.iter().any(|(n, _)| *n == label) {
            let scale = match t.body.autofit {
                Some(AutoFit::Shrink { font_scale, .. }) => font_scale.unwrap_or(1.0),
                _ => 1.0,
            };
            let size = t
                .paragraphs
                .iter()
                .flat_map(|p| p.runs.iter())
                .find(|r| !r.text.trim().is_empty())
                .and_then(|r| r.props.size)
                .expect("node run has an explicit size");
            out.push((label, size * scale));
        }
    }
    if let ShapeKind::Group { children, .. } = &s.kind {
        for c in children {
            node_sizes(c, out);
        }
    }
}

fn opened_sizes() -> Vec<(String, f64)> {
    let bytes = without_drawing(&saved_org_chart());
    let (p, _) = deckcraft_engine::cmd::file::open_checked("org.pptx", &bytes).expect("open");
    let g = p.slides[0].shapes.iter().find(|s| s.diagram.is_some()).expect("a SmartArt group");
    let mut out = vec![];
    node_sizes(g, &mut out);
    assert_eq!(out.len(), TEXTS.len(), "one text shape per node: {out:?}");
    out
}

#[test]
fn org_chart_nodes_share_one_text_size() {
    let sizes = opened_sizes();
    let lo = sizes.iter().map(|s| s.1).fold(f64::INFINITY, f64::min);
    let hi = sizes.iter().map(|s| s.1).fold(f64::NEG_INFINITY, f64::max);
    assert!(hi - lo <= 0.05, "every node at one size (PowerPoint: all 9 boxes 16 pt); got {sizes:?}");
}

#[test]
fn org_chart_shared_size_is_the_one_the_tightest_box_fits() {
    let sizes = opened_sizes();
    for (label, size) in &sizes {
        assert!((size - 16.0).abs() <= 0.3, "{label}: PowerPoint draws every node at 16 pt (15.96 in its PDF); got {sizes:?}");
    }
}
