//! SmartArt connectors laid out from the outline take their line from the quick style (`a:lnRef@idx`
//! into the theme's line styles) and their colour from the colour definition's `dgm:linClrLst`, as
//! PowerPoint draws them: with the default simple1 / accent1_2 definitions and an Office 2007 theme,
//! PowerPoint's connectors are 2 pt wide in #3D6696 (accent1 4F81BD with shade 60%).

use deckcraft_color::{ColorTransform, SchemeSlot};
use deckcraft_geom::Xfrm;
use deckcraft_model::style::{ColorRef, Fill};
use deckcraft_model::{Diagram, DiagramNode, Shape, ShapeKind};

fn node(text: &str, level: u8) -> DiagramNode {
    DiagramNode { text: text.into(), level, picture: None, assistant: false, title: String::new(), hier_branch: None }
}

fn collect<'a>(s: &'a Shape, out: &mut Vec<&'a Shape>) {
    if s.name == "Diagram connector" {
        out.push(s);
    }
    if let ShapeKind::Group { children, .. } = &s.kind {
        for c in children {
            collect(c, out);
        }
    }
}

fn connectors(style_xml: Option<&str>, colors_xml: Option<&str>) -> Vec<Shape> {
    let d = Diagram {
        kind: "orgChart".into(),
        nodes: vec![node("Top", 0), node("Left", 1), node("Right", 1), node("Leaf", 2)],
        style_xml: style_xml.map(str::to_string),
        colors_xml: colors_xml.map(str::to_string),
        ..Default::default()
    };
    let shapes = deckcraft_engine::cmd::smartart::layout(&d, Xfrm::new(36.0, 126.0, 648.0, 356.375));
    let mut out = vec![];
    for s in &shapes {
        collect(s, &mut out);
    }
    let out: Vec<Shape> = out.into_iter().cloned().collect();
    assert!(out.len() >= 3, "an org chart of 4 nodes has connectors; got {}", out.len());
    out
}

const STYLE_IDX1: &str = r#"<dgm:styleDef xmlns:dgm="http://schemas.openxmlformats.org/drawingml/2006/diagram" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" uniqueId="urn:microsoft.com/office/officeart/2005/8/quickstyle/simple1"><dgm:styleLbl name="parChTrans1D2"><dgm:style><a:lnRef idx="1"><a:scrgbClr r="0" g="0" b="0"/></a:lnRef><a:fillRef idx="0"><a:scrgbClr r="0" g="0" b="0"/></a:fillRef><a:effectRef idx="0"><a:scrgbClr r="0" g="0" b="0"/></a:effectRef><a:fontRef idx="minor"/></dgm:style></dgm:styleLbl><dgm:styleLbl name="parChTrans1D3"><dgm:style><a:lnRef idx="1"><a:scrgbClr r="0" g="0" b="0"/></a:lnRef><a:fillRef idx="0"><a:scrgbClr r="0" g="0" b="0"/></a:fillRef><a:effectRef idx="0"><a:scrgbClr r="0" g="0" b="0"/></a:effectRef><a:fontRef idx="minor"/></dgm:style></dgm:styleLbl></dgm:styleDef>"#;

const COLORS_ACCENT2: &str = r#"<dgm:colorsDef xmlns:dgm="http://schemas.openxmlformats.org/drawingml/2006/diagram" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" uniqueId="urn:microsoft.com/office/officeart/2005/8/colors/accent2_2"><dgm:styleLbl name="parChTrans1D2"><dgm:fillClrLst meth="repeat"><a:schemeClr val="accent2"/></dgm:fillClrLst><dgm:linClrLst meth="repeat"><a:schemeClr val="accent2"><a:shade val="80000"/></a:schemeClr></dgm:linClrLst></dgm:styleLbl><dgm:styleLbl name="parChTrans1D3"><dgm:fillClrLst meth="repeat"><a:schemeClr val="accent2"/></dgm:fillClrLst><dgm:linClrLst meth="repeat"><a:schemeClr val="accent2"><a:shade val="80000"/></a:schemeClr></dgm:linClrLst></dgm:styleLbl></dgm:colorsDef>"#;

#[test]
fn default_connectors_use_theme_line_two_in_accent1_shade_60() {
    for c in connectors(None, None) {
        let st = c.style.as_ref().expect("connector carries a shape style so the theme line resolves");
        assert_eq!(st.line_ref.0, 2, "simple1 lnRef idx 2");
        assert_eq!(st.line_ref.1, ColorRef::scheme(SchemeSlot::Accent1).with(ColorTransform::Shade(60_000)));
        assert!(c.line.as_ref().and_then(|l| l.width).is_none(), "no hard-coded width: {:?}", c.line);
        assert_eq!(c.fill, Some(Fill::None));
    }
}

#[test]
fn quick_style_line_index_is_honoured() {
    for c in connectors(Some(STYLE_IDX1), None) {
        assert_eq!(c.style.as_ref().map(|s| s.line_ref.0), Some(1), "lnRef idx 1 from the quick style");
    }
}

#[test]
fn colour_definition_line_colour_is_honoured() {
    for c in connectors(None, Some(COLORS_ACCENT2)) {
        let st = c.style.as_ref().expect("styled connector");
        assert_eq!(st.line_ref.1, ColorRef::scheme(SchemeSlot::Accent2).with(ColorTransform::Shade(80_000)));
        assert!(c.line.as_ref().and_then(|l| l.width).is_none());
    }
}
