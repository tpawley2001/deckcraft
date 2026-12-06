//! `p:attrName` values are matched case-insensitively (ECMA-376 Part 1 §19.5.7; PowerPoint treats
//! the names as case-insensitive): a behaviour spelled `PPT_Y` or `Style.Visibility` plays exactly
//! like the lowercase spelling.

use super::*;

fn spec() -> EffectSpec {
    EffectSpec {
        class: AnimClass::Entrance,
        effect: "x".into(),
        option: String::new(),
        accel: 0.0,
        decel: 0.0,
        bounce: 0.0,
        amount: None,
        color: None,
        path: None,
        kept: None,
        has_text: false,
        grays_own_fill: false,
        xf: deckcraft_model::Xfrm::new(100.0, 100.0, 200.0, 100.0),
        slide_w: 960.0,
        slide_h: 540.0,
    }
}

fn anim(attr: &str, from: &str, to: &str) -> String {
    format!(
        r#"<l><anim calcmode="lin" valueType="num"><cBhvr><cTn dur="1000" fill="hold"/><attrNameLst><attrName>{attr}</attrName></attrNameLst></cBhvr><tavLst><tav tm="0"><val><strVal val="{from}"/></val></tav><tav tm="100000"><val><strVal val="{to}"/></val></tav></tavLst></anim></l>"#
    )
}

/// A `p:set` on `attr` next to a (lowercase) opacity fade: a list of only visibility sets isn't
/// played as kept behaviours.
fn set(attr: &str, to: &str) -> String {
    format!(
        r#"<l><anim calcmode="lin" valueType="num"><cBhvr><cTn dur="1000" fill="hold"/><attrNameLst><attrName>style.opacity</attrName></attrNameLst></cBhvr><tavLst><tav tm="0"><val><strVal val="1"/></val></tav><tav tm="100000"><val><strVal val="1"/></val></tav></tavLst></anim><set><cBhvr><cTn dur="1" fill="hold"><stCondLst><cond delay="0"/></stCondLst></cTn><attrNameLst><attrName>{attr}</attrName></attrNameLst></cBhvr><to><strVal val="{to}"/></to></set></l>"#
    )
}

fn state(xml: &str, p: f64) -> AnimState {
    let k = KeptPlay::parse(xml, &spec()).unwrap_or_else(|| panic!("parses: {xml}"));
    k.state(&spec(), p, Rgba::rgb(0, 0, 0))
}

#[test]
fn upper_case_ppt_y_moves_like_ppt_y() {
    let lower = anim("ppt_y", "#ppt_y", "#ppt_y-0.1");
    let upper = anim("PPT_Y", "#ppt_y", "#ppt_y-0.1");
    assert!((state(&lower, 1.0).offset_y + 54.0).abs() < 1e-6, "lowercase baseline: {:?}", state(&lower, 1.0));
    for p in [0.5, 1.0] {
        assert_eq!(state(&upper, p), state(&lower, p), "PPT_Y at {p}");
    }
}

#[test]
fn mixed_case_style_opacity_fades_like_lowercase() {
    let lower = anim("style.opacity", "0", "1");
    let mixed = anim("Style.Opacity", "0", "1");
    assert!((state(&lower, 0.5).opacity - 0.5).abs() < 1e-6, "lowercase baseline: {:?}", state(&lower, 0.5));
    assert_eq!(state(&mixed, 0.5), state(&lower, 0.5));
}

#[test]
fn upper_case_style_visibility_hides_like_lowercase() {
    let lower = set("style.visibility", "hidden");
    let upper = set("STYLE.VISIBILITY", "hidden");
    assert!(!state(&lower, 1.0).visible, "lowercase baseline hides");
    assert_eq!(state(&upper, 1.0), state(&lower, 1.0));
}

#[test]
fn upper_case_r_rotates_like_r() {
    let lower = anim("r", "0", "90");
    let upper = anim("R", "0", "90");
    assert!(state(&lower, 1.0).rotate.abs() > 1.0, "lowercase baseline rotates: {:?}", state(&lower, 1.0));
    assert_eq!(state(&upper, 1.0), state(&lower, 1.0));
}
