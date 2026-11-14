//! SmartArt node text insets follow the file's own layout definition (`Diagram::layout_xml`):
//! `<dgm:constr type="lMarg|rMarg|tMarg|bMarg" refType="primFontSz" fact=".."/>` (ECMA-376 Part 1,
//! 21.4.2.8). Older Organization Chart variants (uniqueId `.../orgChart1#3`) carry no margin constraints,
//! and Microsoft 365 PowerPoint then draws the nodes with the body's default insets (7.2 / 3.6 pt):
//! measured in its PDF of such a deck, node text is 16 pt in 104 pt boxes, which only fits with 7.2 pt
//! left/right insets. A diagram without its own layout part keeps the built-in orgChart1 rule (0.05 x size).

use deckcraft_geom::Xfrm;
use deckcraft_model::{Diagram, DiagramNode, Shape};

const NS: &str = "http://schemas.openxmlformats.org/drawingml/2006/diagram";

fn layout_def(id: &str, extra: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><dgm:layoutDef xmlns:dgm="{NS}" uniqueId="{id}"><dgm:title val=""/><dgm:desc val=""/><dgm:catLst><dgm:cat type="hierarchy" pri="1000"/></dgm:catLst><dgm:layoutNode name="hierChild1"><dgm:constrLst><dgm:constr type="primFontSz" for="des" ptType="node" op="equ"/></dgm:constrLst><dgm:layoutNode name="rootText1" styleLbl="node0"><dgm:varLst><dgm:chPref val="3"/></dgm:varLst><dgm:alg type="tx"/><dgm:shape type="rect"/><dgm:presOf axis="desOrSelf" ptType="node"/><dgm:constrLst>{extra}</dgm:constrLst><dgm:ruleLst><dgm:rule type="primFontSz" val="5" fact="NaN" max="NaN"/></dgm:ruleLst></dgm:layoutNode></dgm:layoutNode></dgm:layoutDef>"#
    )
}

fn org_chart(layout_xml: Option<String>) -> Diagram {
    let texts = [("Top", 0u8), ("Mid-Left", 1), ("Bottom-Left", 2), ("Mid-Right", 1), ("Bottom-Right", 2)];
    let nodes = texts.iter().map(|(t, l)| DiagramNode { text: (*t).into(), level: *l, ..Default::default() }).collect();
    Diagram {
        kind: "orgChart".into(),
        nodes,
        layout_id: "urn:microsoft.com/office/officeart/2005/8/layout/orgChart1#3".into(),
        layout_xml,
        ..Default::default()
    }
}

/// (size, l, r, t, b) of every shape that shows node text.
fn node_insets(d: &Diagram) -> Vec<(f64, Option<f64>, Option<f64>, Option<f64>, Option<f64>)> {
    let shapes: Vec<Shape> = deckcraft_engine::cmd::smartart::layout(d, Xfrm::new(36.0, 126.0, 648.0, 356.375));
    let v: Vec<_> = shapes
        .iter()
        .filter_map(|sh| {
            let t = sh.text.as_ref()?;
            if t.paragraphs.iter().all(|p| p.runs.iter().all(|r| r.text.trim().is_empty())) {
                return None;
            }
            let size = t.paragraphs.iter().flat_map(|p| p.runs.iter()).find_map(|r| r.props.size)?;
            Some((size, t.body.inset_l, t.body.inset_r, t.body.inset_t, t.body.inset_b))
        })
        .collect();
    assert_eq!(v.len(), 5, "one text box per node");
    v
}

fn near(a: Option<f64>, b: f64) -> bool {
    a.is_some_and(|a| (a - b).abs() < 1e-6)
}

#[test]
fn diagram_without_its_own_layout_part_keeps_the_built_in_org_chart_margins() {
    for (s, l, r, t, b) in node_insets(&org_chart(None)) {
        for m in [l, r, t, b] {
            assert!(near(m, 0.05 * s), "inset {m:?} for size {s}");
        }
    }
}

#[test]
fn layout_part_without_margin_constraints_keeps_the_default_insets() {
    let xml = layout_def("urn:microsoft.com/office/officeart/2005/8/layout/orgChart1#3", "");
    for (s, l, r, t, b) in node_insets(&org_chart(Some(xml))) {
        assert_eq!((l, r, t, b), (None, None, None, None), "size {s}");
    }
}

#[test]
fn layout_part_margin_constraints_set_each_side_from_the_font_size() {
    let extra = r#"<dgm:constr type="lMarg" refType="primFontSz" fact="0.1"/><dgm:constr type="rMarg" refType="primFontSz" fact="0.1"/><dgm:constr type="tMarg" refType="primFontSz" fact="0.2"/><dgm:constr type="bMarg" refType="primFontSz" fact="0.2"/>"#;
    let xml = layout_def("urn:microsoft.com/office/officeart/2005/8/layout/orgChart1", extra);
    for (s, l, r, t, b) in node_insets(&org_chart(Some(xml))) {
        assert!(near(l, 0.1 * s) && near(r, 0.1 * s), "l/r {l:?} {r:?} for size {s}");
        assert!(near(t, 0.2 * s) && near(b, 0.2 * s), "t/b {t:?} {b:?} for size {s}");
    }
}

#[test]
fn margin_constraints_not_relative_to_the_font_size_are_ignored() {
    let extra = r#"<dgm:constr type="lMarg" refType="w" fact="0.1"/>"#;
    let xml = layout_def("urn:microsoft.com/office/officeart/2005/8/layout/orgChart1#3", extra);
    for (s, l, r, t, b) in node_insets(&org_chart(Some(xml))) {
        assert_eq!((l, r, t, b), (None, None, None, None), "size {s}");
    }
}
