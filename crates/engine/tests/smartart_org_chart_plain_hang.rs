//! Organization Chart (orgChart1) laid out from its outline when no node is an assistant, as
//! PowerPoint draws it when the file has no pre-drawn drawing part: a column of leaf children hangs
//! with its left edge a quarter box in from the parent's left edge (trunk near the parent's left
//! edge), and sibling subtrees pack row by row, so a deep subtree doesn't push a leaf sibling away.
//!
//! Expected boxes and trunks were measured from Microsoft 365 PowerPoint's PDF of the same outline
//! in a frame at x 36, y 126, 648 x 356.375 pt.

use deckcraft_geom::Xfrm;
use deckcraft_model::{Diagram, DiagramNode, Shape, ShapeKind};

const FRAME: (f64, f64, f64, f64) = (36.0, 126.0, 648.0, 356.375);
const TOL: f64 = 4.0;

fn node(text: &str, level: u8) -> DiagramNode {
    DiagramNode { text: text.into(), level, picture: None, assistant: false, title: String::new(), hier_branch: None }
}

fn text_of(s: &Shape) -> Option<String> {
    s.text.as_ref().map(|t| t.paragraphs.iter().flat_map(|p| p.runs.iter().map(|r| r.text.clone())).collect::<Vec<_>>().join("").trim().to_string())
}

/// Every leaf shape of the laid-out chart: (text or "", xfrm).
fn collect(s: &Shape, out: &mut Vec<(String, Xfrm)>) {
    if let ShapeKind::Group { children, .. } = &s.kind {
        for c in children {
            collect(c, out);
        }
    } else if let Some(x) = s.xfrm {
        out.push((text_of(s).unwrap_or_default(), x));
    }
}

fn shapes() -> Vec<(String, Xfrm)> {
    let nodes = vec![
        node("Top", 0),
        node("Mid-Left", 1),
        node("Bottom-Left", 2),
        node("Bottom-Left", 2),
        node("Mid-Right", 1),
        node("Bottom-Right", 2),
        node("Temp", 3),
        node("Assistant", 4),
        node("Bottom-Right", 2),
    ];
    let d = Diagram { kind: "orgChart".into(), nodes, ..Default::default() };
    let area = Xfrm::new(FRAME.0, FRAME.1, FRAME.2, FRAME.3);
    let mut out = vec![];
    for s in deckcraft_engine::cmd::smartart::layout(&d, area) {
        collect(&s, &mut out);
    }
    out
}

fn boxes() -> Vec<(String, Xfrm)> {
    let mut b: Vec<(String, Xfrm)> = shapes().into_iter().filter(|(t, _)| !t.is_empty()).collect();
    b.sort_by(|a, b| a.1.y.total_cmp(&b.1.y).then(a.1.x.total_cmp(&b.1.x)));
    b
}

#[test]
fn leaf_columns_hang_a_quarter_box_in_and_subtrees_pack_row_by_row() {
    // PowerPoint visible fill + half the 2 pt outline: x/y - 1, width/height + 2.
    // (text, x, y) of each shape corner; every shape is 106.5 x 53.5 pt.
    let expected: [(&str, f64, f64); 9] = [
        ("Top", 274.5, 126.0),
        ("Mid-Left", 164.5, 202.0),
        ("Mid-Right", 384.5, 202.0),
        ("Bottom-Left", 191.0, 277.5),
        ("Bottom-Right", 320.0, 277.5),
        ("Bottom-Right", 449.0, 277.5),
        ("Bottom-Left", 191.0, 353.0),
        ("Temp", 320.0, 353.0),
        ("Assistant", 346.5, 429.0),
    ];
    let got = boxes();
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
fn hanging_trunks_run_near_the_parents_left_edge() {
    // PowerPoint's vertical connectors down to the hanging columns: x 175.75 under Mid-Left
    // (bottom 254.5) and x 331.0 under Temp (bottom 405.5).
    let lines: Vec<Xfrm> = shapes().into_iter().filter(|(t, x)| t.is_empty() && x.w <= 1.0 && x.h > 5.0).map(|(_, x)| x).collect();
    for (tx, top) in [(175.75, 254.5), (331.0, 405.5)] {
        let hit = lines.iter().any(|l| (l.x + l.w / 2.0 - tx).abs() <= 3.0 && (l.y - top).abs() <= 3.0);
        assert!(hit, "a vertical trunk at x {tx} starting at y {top}; vertical lines: {lines:?}");
    }
}

#[test]
fn no_two_boxes_overlap() {
    let got = boxes();
    for (i, (ta, a)) in got.iter().enumerate() {
        for (tb, b) in &got[i + 1..] {
            let overlap = a.x < b.x + b.w - 0.5 && b.x < a.x + a.w - 0.5 && a.y < b.y + b.h - 0.5 && b.y < a.y + a.h - 0.5;
            assert!(!overlap, "{ta} {a:?} overlaps {tb} {b:?}");
        }
    }
}
