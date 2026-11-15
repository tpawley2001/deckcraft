//! SmartArt laid out from the outline (no drawing part) with one of PowerPoint's 3-D quick styles
//! stored in the file (`dgm:styleDef`, ECMA-376 §21.4.4): each node takes its shape style from the
//! quick style's style label (`dgm:styleLbl`, the `node1`/`asst0` labels of orgChart1), not from our
//! built-in approximation of the style. The 3-D Style 2 (`quickstyle/3d2`) node label says: no line
//! (`a:lnRef idx="0"`), the theme's 3rd fill style (`a:fillRef idx="3"`, a dark gradient in the
//! Office 2007 theme), the theme's 2nd effect style (`a:effectRef idx="2"`, a soft drop shadow),
//! a plastic top bevel `relaxedInset` 10 x 2 pt (`bevelT w=127000 h=25400`) lit by `threePt` with
//! the rig rotated (`rev=7500000`).
//!
//! PowerPoint (Microsoft 365, PDF of an orgChart1 deck with this quick style and accent1_2 colours)
//! draws saturated blue gradient boxes with a bevel and a shadow, white text, no outline; we drew
//! flat light-blue boxes with our own `inset` guess (matte, 10 x 6 pt bevel, solid accent fill).

use deckcraft_color::SchemeSlot;
use deckcraft_geom::Xfrm;
use deckcraft_model::style::ColorRef;
use deckcraft_model::{Diagram, DiagramNode, Shape, ShapeKind};

const FRAME: (f64, f64, f64, f64) = (36.0, 126.0, 648.0, 356.375);

const LABEL_3D2: &str = r#"<dgm:scene3d><a:camera prst="orthographicFront"/><a:lightRig rig="threePt" dir="t"><a:rot lat="0" lon="0" rev="7500000"/></a:lightRig></dgm:scene3d><dgm:sp3d prstMaterial="plastic"><a:bevelT w="127000" h="25400" prst="relaxedInset"/></dgm:sp3d><dgm:txPr/><dgm:style><a:lnRef idx="0"><a:scrgbClr r="0" g="0" b="0"/></a:lnRef><a:fillRef idx="3"><a:scrgbClr r="0" g="0" b="0"/></a:fillRef><a:effectRef idx="2"><a:scrgbClr r="0" g="0" b="0"/></a:effectRef><a:fontRef idx="minor"><a:schemeClr val="lt1"/></a:fontRef></dgm:style>"#;

const LABEL_FLAT: &str = r#"<dgm:scene3d><a:camera prst="orthographicFront"/><a:lightRig rig="threePt" dir="t"/></dgm:scene3d><dgm:sp3d/><dgm:txPr/><dgm:style><a:lnRef idx="2"><a:scrgbClr r="0" g="0" b="0"/></a:lnRef><a:fillRef idx="1"><a:scrgbClr r="0" g="0" b="0"/></a:fillRef><a:effectRef idx="0"><a:scrgbClr r="0" g="0" b="0"/></a:effectRef><a:fontRef idx="minor"><a:schemeClr val="lt1"/></a:fontRef></dgm:style>"#;

fn style_def(id: &str, label: &str) -> String {
    let lbl = |n: &str| format!(r#"<dgm:styleLbl name="{n}">{label}</dgm:styleLbl>"#);
    format!(
        r#"<dgm:styleDef xmlns:dgm="http://schemas.openxmlformats.org/drawingml/2006/diagram" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" uniqueId="urn:microsoft.com/office/officeart/2005/8/quickstyle/{id}">{}{}{}</dgm:styleDef>"#,
        lbl("node0"),
        lbl("node1"),
        lbl("asst0")
    )
}

fn node(text: &str, level: u8, assistant: bool) -> DiagramNode {
    DiagramNode { text: text.into(), level, picture: None, assistant, title: String::new(), hier_branch: None }
}

fn text_of(s: &Shape) -> Option<String> {
    s.text.as_ref().map(|t| t.paragraphs.iter().flat_map(|p| p.runs.iter().map(|r| r.text.clone())).collect::<Vec<_>>().join("").trim().to_string())
}

fn collect(s: &Shape, out: &mut Vec<Shape>) {
    if text_of(s).is_some_and(|t| !t.is_empty()) {
        out.push(s.clone());
    }
    if let ShapeKind::Group { children, .. } = &s.kind {
        for c in children {
            collect(c, out);
        }
    }
}

fn boxes(style: &str, style_xml: Option<String>) -> Vec<Shape> {
    let nodes = vec![node("Top", 0, false), node("Left", 1, false), node("Right", 1, false), node("Leaf", 2, false), node("Helper", 1, true)];
    let d = Diagram { kind: "orgChart".into(), nodes, style: style.into(), style_xml, ..Default::default() };
    let mut out = vec![];
    for s in deckcraft_engine::cmd::smartart::layout(&d, Xfrm::new(FRAME.0, FRAME.1, FRAME.2, FRAME.3)) {
        collect(&s, &mut out);
    }
    assert_eq!(out.len(), 5, "one text box per node");
    out
}

#[test]
fn stored_3d_quick_style_nodes_take_the_label_style_refs() {
    for b in boxes("inset", Some(style_def("3d2", LABEL_3D2))) {
        let st = b.style.as_ref().expect("node carries a shape style");
        assert_eq!(st.fill_ref.0, 3, "fillRef idx 3 (theme fill style 3): {:?}", text_of(&b));
        assert_eq!(st.fill_ref.1, ColorRef::scheme(SchemeSlot::Accent1), "phClr = the colour definition's fill (accent1_2 default)");
        assert_eq!(st.line_ref.0, 0, "lnRef idx 0 = no line");
        assert_eq!(st.effect_ref.0, 2, "effectRef idx 2 (theme effect style 2)");
        assert!(b.fill.is_none(), "no own fill: the theme's fill style 3 must resolve, got {:?}", b.fill);
    }
}

#[test]
fn stored_3d_quick_style_nodes_draw_no_outline() {
    for b in boxes("inset", Some(style_def("3d2", LABEL_3D2))) {
        let own_visible_line =
            b.line.as_ref().is_some_and(|l| !matches!(l.fill, Some(deckcraft_model::style::Fill::None)) && (l.fill.is_some() || l.width.is_some()));
        assert!(!own_visible_line, "lnRef idx 0: no outline, got {:?}", b.line);
    }
}

#[test]
fn stored_3d_quick_style_nodes_keep_the_label_bevel() {
    for b in boxes("inset", Some(style_def("3d2", LABEL_3D2))) {
        let e = b.effects.as_ref().expect("the label's 3-D travels with the node");
        assert_eq!(e.bevel.as_deref(), Some("relaxedInset"));
        let raw = e.raw3d.as_deref().expect("scene3d + sp3d kept");
        assert!(raw.contains(r#"w="127000""#) && raw.contains(r#"h="25400""#), "10 x 2 pt bevel from the label: {raw}");
        assert!(raw.contains(r#"prstMaterial="plastic""#), "plastic material from the label: {raw}");
        assert!(raw.contains(r#"rev="7500000""#), "light rig rotation from the label: {raw}");
        assert!(!raw.contains("dgm:"), "written as DrawingML a:scene3d / a:sp3d: {raw}");
    }
}

#[test]
fn built_in_inset_style_without_stored_part_is_unchanged() {
    // Guard: a style picked in the app (no stored quick style part) keeps today's look.
    for b in boxes("inset", None) {
        assert!(b.fill.is_some(), "built-in inset keeps its own fill");
        let e = b.effects.as_ref().expect("built-in inset has a bevel");
        assert_eq!(e.bevel.as_deref(), Some("relaxedInset"));
    }
}

#[test]
fn stored_flat_quick_style_is_unchanged() {
    // Guard: only labels with a 3-D bevel switch to the stored refs in this change; flat quick
    // styles (simple1..5) keep today's painting.
    for b in boxes("", Some(style_def("simple1", LABEL_FLAT))) {
        assert!(b.fill.is_some(), "simple1 keeps its own solid fill");
        assert!(b.effects.as_ref().is_none_or(|e| e.raw3d.is_none()), "no 3-D on a flat style");
    }
}
