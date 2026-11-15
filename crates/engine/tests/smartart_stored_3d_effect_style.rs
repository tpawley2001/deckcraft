//! SmartArt laid out from the outline with a stored 3-D quick style: the node keeps the label's 3-D
//! (bevel, material, light rig) as its own and still draws the effect list of the theme effect
//! style its `effectRef` names (ECMA-376 §20.1.4.2.8: own 3-D replaces only the style's 3-D).

use std::sync::Arc;

use deckcraft_color::ColorTransform;
use deckcraft_color::SchemeSlot;
use deckcraft_geom::Xfrm;
use deckcraft_model::resolve::Ctx;
use deckcraft_model::style::{ColorRef, Effects, Shadow};
use deckcraft_model::{Diagram, DiagramNode, Rgba, Shape, defaults};

const STYLE_3D: &str = r#"<dgm:styleDef xmlns:dgm="http://schemas.openxmlformats.org/drawingml/2006/diagram" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><dgm:styleLbl name="node1"><dgm:scene3d><a:camera prst="orthographicFront"/><a:lightRig rig="threePt" dir="t"><a:rot lat="0" lon="0" rev="7500000"/></a:lightRig></dgm:scene3d><dgm:sp3d prstMaterial="plastic"><a:bevelT w="127000" h="25400" prst="relaxedInset"/></dgm:sp3d><dgm:style><a:lnRef idx="0"><a:scrgbClr r="0" g="0" b="0"/></a:lnRef><a:fillRef idx="3"><a:scrgbClr r="0" g="0" b="0"/></a:fillRef><a:effectRef idx="2"><a:scrgbClr r="0" g="0" b="0"/></a:effectRef><a:fontRef idx="minor"><a:schemeClr val="lt1"/></a:fontRef></dgm:style></dgm:styleLbl></dgm:styleDef>"#;

fn shadow(color: ColorRef) -> Shadow {
    Shadow {
        color,
        blur: 3.07,
        dist: 2.0,
        dir: 90.0,
        inner: false,
        sx: 1.0,
        sy: 1.0,
        kx: 0.0,
        ky: 0.0,
        align: String::new(),
        rotate_with_shape: false,
    }
}

fn nodes(p: &deckcraft_model::Presentation, style_xml: Option<&str>) -> Vec<Shape> {
    let n = |t: &str, level| DiagramNode { text: t.into(), level, ..Default::default() };
    let d = Diagram {
        kind: "orgChart".into(),
        nodes: vec![n("Top", 0), n("Left", 1)],
        colors: "accent1_2".into(),
        style: "inset".into(),
        style_xml: style_xml.map(Into::into),
        ..Default::default()
    };
    let ctx = Ctx::for_slide(p, &p.slides[0]).expect("ctx");
    deckcraft_engine::cmd::smartart::layout_fitted(&d, Xfrm::new(36.0, 126.0, 648.0, 356.375), &ctx)
        .into_iter()
        .filter(|s| s.text.as_ref().is_some_and(|t| t.paragraphs.iter().any(|p| !p.runs.is_empty())))
        .collect()
}

fn presentation(effect2: Effects) -> deckcraft_model::Presentation {
    let mut p = defaults::new_presentation(None);
    let m = Arc::make_mut(&mut p.masters[0]);
    m.theme.format.effects = vec![Effects::default(), effect2, Effects::default()];
    p
}

#[test]
fn node_draws_the_theme_effect_style_shadow_with_the_label_3d() {
    let black35 = ColorRef::rgb(Rgba { r: 0, g: 0, b: 0, a: 255 }).with(ColorTransform::Alpha(35_000));
    let p = presentation(Effects { outer_shadow: Some(shadow(black35.clone())), ..Default::default() });
    let v = nodes(&p, Some(STYLE_3D));
    assert_eq!(v.len(), 2);
    let ctx = Ctx::for_slide(&p, &p.slides[0]).expect("ctx");
    for s in &v {
        let (e, _) = deckcraft_model::resolve::effects(&ctx, s);
        let e = e.expect("effects");
        let sh = e.outer_shadow.expect("theme effect style 2's outer shadow");
        assert_eq!(sh.color, black35);
        assert!((sh.blur - 3.07).abs() < 1e-9 && (sh.dist - 2.0).abs() < 1e-9);
        assert_eq!(e.bevel.as_deref(), Some("relaxedInset"), "the label's bevel");
        let raw = e.raw3d.expect("the label's 3-D");
        assert!(raw.contains(r#"prstMaterial="plastic""#) && raw.contains(r#"rev="7500000""#), "{raw}");
    }
}

#[test]
fn placeholder_colour_in_the_effect_style_becomes_the_node_colour() {
    let ph = ColorRef::scheme(SchemeSlot::PhClr).with(ColorTransform::Shade(50_000));
    let p = presentation(Effects { outer_shadow: Some(shadow(ph)), ..Default::default() });
    for s in nodes(&p, Some(STYLE_3D)) {
        let c = s.effects.as_ref().and_then(|e| e.outer_shadow.as_ref()).map(|sh| sh.color.clone());
        assert_eq!(c, Some(ColorRef::scheme(SchemeSlot::Accent1).with(ColorTransform::Shade(50_000))));
    }
}

#[test]
fn built_in_style_without_stored_part_gets_no_theme_shadow() {
    let black = ColorRef::rgb(Rgba { r: 0, g: 0, b: 0, a: 255 });
    let p = presentation(Effects { outer_shadow: Some(shadow(black)), ..Default::default() });
    for s in nodes(&p, None) {
        assert!(s.effects.as_ref().is_some_and(|e| e.outer_shadow.is_none()), "built-in inset draws no shadow");
    }
}
