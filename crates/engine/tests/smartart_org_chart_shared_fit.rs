//! The one text size an organization chart's nodes share is the one the tightest box fits: the box
//! with the longest label does not overflow at it, and a short outline keeps the full size.

use deckcraft_geom::Xfrm;
use deckcraft_model::resolve::Ctx;
use deckcraft_model::text::AutoFit;
use deckcraft_model::{Diagram, DiagramNode, Shape, defaults};

const BASE: f64 = 20.0;

fn node(text: &str, level: u8) -> DiagramNode {
    DiagramNode { text: text.into(), level, picture: None, assistant: false, title: String::new(), hier_branch: None }
}

/// The node text shapes (those showing one of `labels`) of `kind` laid out from `nodes`, fitted.
fn fitted(kind: &str, nodes: &[DiagramNode]) -> (deckcraft_model::Presentation, Vec<Shape>) {
    let p = defaults::new_presentation(None);
    let d = Diagram { kind: kind.into(), nodes: nodes.to_vec(), ..Default::default() };
    let ctx = Ctx::for_slide(&p, &p.slides[0]).expect("ctx");
    let v = deckcraft_engine::cmd::smartart::layout_fitted(&d, Xfrm::new(36.0, 126.0, 648.0, 356.375), &ctx);
    let v = v.into_iter().filter(|s| nodes.iter().any(|n| label(s) == n.text)).collect();
    (p, v)
}

fn label(s: &Shape) -> String {
    s.text.as_ref().map(|t| t.paragraphs.iter().flat_map(|p| p.runs.iter().map(|r| r.text.clone())).collect::<String>()).unwrap_or_default()
}

/// Run size x stored shrink scale.
fn effective(s: &Shape) -> f64 {
    let t = s.text.as_ref().expect("text");
    let scale = match t.body.autofit {
        Some(AutoFit::Shrink { font_scale, .. }) => font_scale.unwrap_or(1.0),
        _ => 1.0,
    };
    t.paragraphs.iter().flat_map(|p| p.runs.iter()).find_map(|r| r.props.size).expect("size") * scale
}

#[test]
fn longest_label_fits_at_the_shared_size() {
    // The words are measured in the theme font, so the longest one must be wider than its box
    // (133.6 pt here) at the base size: "Bottom-Right" alone fits at 20 pt.
    let nodes =
        [node("Top", 0), node("Mid-Left", 1), node("Bottom-Left", 2), node("Mid-Right", 1), node("Bottom-Rightmost", 2), node("Bottom-Right", 2)];
    let (p, v) = fitted("orgChart", &nodes);
    assert_eq!(v.len(), nodes.len());
    let sizes: Vec<f64> = v.iter().map(effective).collect();
    assert!(sizes.iter().all(|s| (s - sizes[0]).abs() <= 0.05), "one size: {sizes:?}");
    assert!(sizes[0] < BASE, "the long labels shrink everything: {sizes:?}");
    let ctx = Ctx::for_slide(&p, &p.slides[0]).expect("ctx");
    let longest = v.iter().max_by_key(|s| label(s).len()).expect("a node");
    let x = longest.xfrm.expect("xfrm");
    let tr = deckcraft_render::shape_geometry(longest, x.w, x.h).text_rect;
    let opts = deckcraft_text::Opts { rect: tr, fields: &deckcraft_text::NoFields, prompt_color: None, no_shrink: false };
    let l = deckcraft_text::layout(&ctx, longest, longest.text.as_ref().expect("text"), &opts);
    assert!(!l.overflow, "{} fits its box at {} pt", label(longest), sizes[0]);
}

#[test]
fn short_outline_keeps_the_base_size() {
    for kind in ["orgChart", "hierarchy"] {
        let nodes = [node("A", 0), node("B", 1), node("C", 1)];
        let (_, v) = fitted(kind, &nodes);
        assert_eq!(v.len(), 3, "{kind}");
        for s in &v {
            assert!((effective(s) - BASE).abs() <= 0.05, "{kind}: {} at {} pt, not shrunk", label(s), effective(s));
        }
    }
}
