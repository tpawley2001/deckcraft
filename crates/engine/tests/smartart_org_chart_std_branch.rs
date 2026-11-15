//! Organization Chart (orgChart1): a node whose `dgm:hierBranch` is `std` (an empty
//! `<dgm:hierBranch/>`, the attribute default) lays its children in a row, parent centred over its
//! first and last child, even when they are all leaves. Without a branch style (or `init`) leaf
//! children below the top level still hang in a column.
//!
//! Expected text-box centres were measured from Microsoft 365 PowerPoint's PDF of the same outline,
//! every node `std`, in a frame at x 36, y 126, 648 x 356.375 pt with no pre-drawn drawing part.

use deckcraft_geom::Xfrm;
use deckcraft_model::{Diagram, DiagramNode, Shape, ShapeKind};

const FRAME: (f64, f64, f64, f64) = (36.0, 126.0, 648.0, 356.375);
const TOL: f64 = 4.0;

const OUTLINE: [(&str, u8); 8] =
    [("Fruit", 0), ("Berries", 1), ("Strawberry", 2), ("Raspberry", 2), ("Melons", 1), ("Cantaloupe", 2), ("Honeydew", 2), ("Watermelon", 2)];

fn node(text: &str, level: u8, branch: Option<&str>) -> DiagramNode {
    let mut v = serde_json::json!({ "text": text, "level": level });
    if let Some(b) = branch {
        v["hierBranch"] = serde_json::Value::from(b);
    }
    serde_json::from_value(v).expect("DiagramNode from JSON")
}

fn text_of(s: &Shape) -> Option<String> {
    s.text.as_ref().map(|t| t.paragraphs.iter().flat_map(|p| p.runs.iter().map(|r| r.text.clone())).collect::<Vec<_>>().join("").trim().to_string())
}

fn collect(s: &Shape, out: &mut Vec<(String, Xfrm)>) {
    if let ShapeKind::Group { children, .. } = &s.kind {
        for c in children {
            collect(c, out);
        }
    } else if let Some(x) = s.xfrm {
        out.push((text_of(s).unwrap_or_default(), x));
    }
}

/// Centre of the text box of every node, by text.
fn centres(branch: Option<&str>) -> Vec<(String, f64, f64)> {
    let nodes = OUTLINE.iter().map(|(t, l)| node(t, *l, branch)).collect();
    let d = Diagram { kind: "orgChart".into(), nodes, ..Default::default() };
    let area = Xfrm::new(FRAME.0, FRAME.1, FRAME.2, FRAME.3);
    let mut out = vec![];
    for s in deckcraft_engine::cmd::smartart::layout(&d, area) {
        collect(&s, &mut out);
    }
    out.into_iter().filter(|(t, _)| !t.is_empty()).map(|(t, x)| (t, x.x + x.w / 2.0, x.y + x.h / 2.0)).collect()
}

fn centre(c: &[(String, f64, f64)], name: &str) -> (f64, f64) {
    let v: Vec<_> = c.iter().filter(|(t, ..)| t == name).collect();
    assert_eq!(v.len(), 1, "one box for {name}: {c:?}");
    (v[0].1, v[0].2)
}

#[test]
fn std_branches_lay_leaf_children_in_a_row_like_powerpoint() {
    let c = centres(Some("std"));
    // (text, x, y) text centres from PowerPoint's PDF.
    let expected = [
        ("Fruit", 326.39, 213.04),
        ("Berries", 156.90, 304.81),
        ("Melons", 495.91, 304.81),
        ("Strawberry", 89.76, 396.59),
        ("Raspberry", 224.08, 396.59),
        ("Cantaloupe", 361.71, 396.59),
        ("Honeydew", 495.91, 396.59),
        ("Watermelon", 630.20, 396.59),
    ];
    for (name, x, y) in expected {
        let (gx, gy) = centre(&c, name);
        assert!((gx - x).abs() <= TOL, "{name} centre x {gx:.2}, PowerPoint {x:.2}: {c:?}");
        assert!((gy - y).abs() <= TOL, "{name} centre y {gy:.2}, PowerPoint {y:.2}: {c:?}");
    }
}

#[test]
fn std_leaf_row_shares_one_y() {
    let c = centres(Some("std"));
    let ys: Vec<f64> = ["Strawberry", "Raspberry", "Cantaloupe", "Honeydew", "Watermelon"].iter().map(|n| centre(&c, n).1).collect();
    for y in &ys {
        assert!((y - ys[0]).abs() < 0.5, "leaf row y {ys:?}");
    }
}

#[test]
fn without_a_branch_style_leaf_children_still_hang() {
    for branch in [None, Some("init")] {
        let c = centres(branch);
        let (_, y1) = centre(&c, "Strawberry");
        let (_, y2) = centre(&c, "Raspberry");
        assert!(y2 > y1 + 10.0, "{branch:?}: Raspberry hangs below Strawberry: {c:?}");
    }
}
