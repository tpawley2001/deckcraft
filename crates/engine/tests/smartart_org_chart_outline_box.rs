//! Organization Chart (orgChart1) without a drawing part: each node's shape is the box PowerPoint
//! draws including its outline. The node style's outline (theme line style 2, 2 pt, lt1) is centred
//! on the shape edge, so the visible fill PowerPoint shows is the shape inset by 1 pt on every side.
//!
//! Expected shapes = Microsoft 365 PowerPoint's visible fill (measured from its PDF at 300 dpi, outline
//! in a frame at x 36, y 126, 648 x 356.375 pt) grown by 1 pt per side.

use deckcraft_geom::Xfrm;
use deckcraft_model::{Diagram, DiagramNode, Shape, ShapeKind};

const FRAME: (f64, f64, f64, f64) = (36.0, 126.0, 648.0, 356.375);
const TOL: f64 = 0.75;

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

fn boxes() -> Vec<(String, Xfrm)> {
    let nodes = vec![
        node("Top", 0, false),
        node("Mid-Left", 1, true),
        node("Bottom-Left", 2, false),
        node("Bottom-Left", 2, false),
        node("Mid-Right", 1, true),
        node("Bottom-Right", 2, false),
        node("Temp", 3, false),
        node("Assistant", 4, true),
        node("Bottom-Right", 2, false),
    ];
    let d = Diagram { kind: "orgChart".into(), nodes, ..Default::default() };
    let area = Xfrm::new(FRAME.0, FRAME.1, FRAME.2, FRAME.3);
    let mut out = vec![];
    for s in deckcraft_engine::cmd::smartart::layout(&d, area) {
        collect(&s, &mut out);
    }
    out
}

/// (text, x, y) of each shape's top-left corner: PowerPoint's visible fill corner minus 1 pt.
const EXPECTED: [(&str, f64, f64); 9] = [
    ("Top", 244.52, 126.2),
    ("Mid-Left", 110.84, 201.8),
    ("Mid-Right", 438.2, 201.8),
    ("Bottom-Left", 180.2, 277.64),
    ("Bottom-Right", 373.64, 277.64),
    ("Bottom-Right", 502.52, 277.64),
    ("Bottom-Left", 180.2, 353.24),
    ("Temp", 373.64, 353.24),
    ("Assistant", 309.08, 428.84),
];

#[test]
fn node_shapes_include_the_outline_like_powerpoint() {
    let got = boxes();
    assert_eq!(got.len(), 9, "{got:?}");
    for (t, g) in &got {
        assert!(
            (g.w - 106.64).abs() <= TOL && (g.h - 53.36).abs() <= TOL,
            "{t}: shape is 106.64 x 53.36 pt (visible 104.64 x 51.36 + 2 pt outline), got {g:?}"
        );
    }
}

#[test]
fn node_shapes_sit_where_powerpoint_draws_them() {
    let got = boxes();
    for (t, x, y) in EXPECTED {
        let hit = got.iter().find(|(gt, g)| gt == t && (g.x - x).abs() <= TOL && (g.y - y).abs() <= TOL);
        assert!(hit.is_some(), "{t} shape at ({x}, {y}); got {got:?}");
    }
}

#[test]
fn rows_are_75_6_pt_apart() {
    let got = boxes();
    let y = |t: &str| got.iter().find(|(g, _)| g == t).map(|(_, x)| x.y).unwrap();
    let pitch = (y("Assistant") - y("Top")) / 4.0;
    assert!((pitch - 75.6).abs() <= 0.25, "row pitch {pitch}, PowerPoint 75.6");
}
