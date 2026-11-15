//! Organization Chart (orgChart1) laid out from its outline, as PowerPoint draws it when the file has
//! no pre-drawn drawing part: assistants keep their own subtrees, the first assistant sits left of
//! the trunk and the second right, children that are all leaves hang in a column below a
//! second-level node, and the graphic fills the frame's height, centred.
//!
//! Expected boxes were measured from Microsoft 365 PowerPoint's PDF of the same outline in a frame
//! at x 36, y 126, 648 x 356.375 pt.

use deckcraft_geom::Xfrm;
use deckcraft_model::{Diagram, DiagramNode, Shape, ShapeKind};

const FRAME: (f64, f64, f64, f64) = (36.0, 126.0, 648.0, 356.375);
const TOL: f64 = 4.0;

fn node(text: &str, level: u8, assistant: bool) -> DiagramNode {
    DiagramNode { text: text.into(), level, picture: None, assistant, title: String::new(), hier_branch: None }
}

fn text_of(s: &Shape) -> Option<String> {
    s.text.as_ref().map(|t| t.paragraphs.iter().flat_map(|p| p.runs.iter().map(|r| r.text.clone())).collect::<Vec<_>>().join("").trim().to_string())
}

fn collect(s: &Shape, out: &mut Vec<(String, Xfrm)>) {
    if let (Some(t), Some(x)) = (text_of(s), s.xfrm)
        && !t.is_empty()
    {
        out.push((t, x));
    }
    if let ShapeKind::Group { children, .. } = &s.kind {
        for c in children {
            collect(c, out);
        }
    }
}

/// The text boxes of the laid-out chart, by text, each list sorted top to bottom then left to right.
fn boxes(nodes: Vec<DiagramNode>) -> Vec<(String, Xfrm)> {
    let d = Diagram { kind: "orgChart".into(), nodes, ..Default::default() };
    let area = Xfrm::new(FRAME.0, FRAME.1, FRAME.2, FRAME.3);
    let mut out = vec![];
    for s in deckcraft_engine::cmd::smartart::layout(&d, area) {
        collect(&s, &mut out);
    }
    out.sort_by(|a, b| a.1.y.total_cmp(&b.1.y).then(a.1.x.total_cmp(&b.1.x)));
    out
}

fn assistants_outline() -> Vec<DiagramNode> {
    vec![
        node("Top", 0, false),
        node("Mid-Left", 1, true),
        node("Bottom-Left", 2, false),
        node("Bottom-Left", 2, false),
        node("Mid-Right", 1, true),
        node("Bottom-Right", 2, false),
        node("Temp", 3, false),
        node("Assistant", 4, true),
        node("Bottom-Right", 2, false),
    ]
}

#[test]
fn assistants_keep_their_subtrees_and_leaf_children_hang() {
    // PowerPoint visible fill + half the 2 pt outline: x/y - 1, width/height + 2.
    // (text, x, y) of each shape corner; every shape is 106.5 x 53.5 pt.
    let expected: [(&str, f64, f64); 9] = [
        ("Top", 244.5, 126.0),
        ("Mid-Left", 111.0, 202.0),
        ("Mid-Right", 438.0, 202.0),
        ("Bottom-Left", 180.0, 277.5),
        ("Bottom-Right", 373.5, 277.5),
        ("Bottom-Right", 502.5, 277.5),
        ("Bottom-Left", 180.0, 353.0),
        ("Temp", 373.5, 353.0),
        ("Assistant", 309.0, 429.0),
    ];
    let got = boxes(assistants_outline());
    assert_eq!(got.len(), expected.len(), "one text box per node: {got:?}");
    for (t, x, y) in expected {
        let hit = got.iter().find(|(gt, g)| gt == t && (g.x - x).abs() <= TOL && (g.y - y).abs() <= TOL);
        assert!(hit.is_some(), "{t} at ({x}, {y}) as PowerPoint draws it; got {got:?}");
    }
    for (t, g) in &got {
        assert!((g.w - 106.5).abs() <= TOL && (g.h - 53.5).abs() <= TOL, "{t} box is 106.5 x 53.5 pt, got {g:?}");
    }
}

#[test]
fn no_two_boxes_overlap() {
    let got = boxes(assistants_outline());
    for (i, (ta, a)) in got.iter().enumerate() {
        for (tb, b) in &got[i + 1..] {
            let overlap = a.x < b.x + b.w - 0.5 && b.x < a.x + a.w - 0.5 && a.y < b.y + b.h - 0.5 && b.y < a.y + a.h - 0.5;
            assert!(!overlap, "{ta} {a:?} overlaps {tb} {b:?}");
        }
    }
}

#[test]
fn plain_org_chart_stays_a_tree_inside_the_frame() {
    // Guard: no assistants; the root sits above its children and every box is inside the frame.
    let got = boxes(vec![
        node("Top", 0, false),
        node("A", 1, false),
        node("A1", 2, false),
        node("B", 1, false),
        node("B1", 2, false),
        node("B2", 2, false),
    ]);
    assert_eq!(got.len(), 6, "{got:?}");
    let y = |t: &str| got.iter().find(|(g, _)| g == t).map(|(_, x)| x.y).unwrap();
    assert!(y("Top") < y("A") && y("A") < y("B1"), "{got:?}");
    for (t, g) in &got {
        assert!(
            g.x >= FRAME.0 - 0.5 && g.y >= FRAME.1 - 0.5 && g.x + g.w <= FRAME.0 + FRAME.2 + 0.5 && g.y + g.h <= FRAME.1 + FRAME.3 + 0.5,
            "{t} {g:?} inside the frame"
        );
    }
}
