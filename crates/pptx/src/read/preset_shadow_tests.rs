use super::effects;
use crate::xml::{El, W, parse};
use deckcraft_model::Effects;

fn source(preset: &str, numbers: &str) -> Effects {
    let xml = format!(
        r#"<a:effectLst xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:prstShdw prst="{preset}" {numbers}><a:schemeClr val="accent2"><a:alpha val="65000"/><a:alphaMod val="80000"/><a:alphaOff val="1000"/></a:schemeClr></a:prstShdw></a:effectLst>"#
    );
    effects(&parse(xml.as_bytes()).unwrap().root)
}

fn saved(fx: &Effects) -> El {
    // Model serialization is the native save boundary.
    let fx = serde_json::from_slice(&serde_json::to_vec(fx).unwrap()).unwrap();
    let mut w = W::frag();
    crate::write::dml::effects(&mut w, &fx);
    parse(&w.finish()).unwrap().root
}

#[test]
fn all_preset_tokens_and_ordered_colour_transforms_survive() {
    for n in 1..=20 {
        let token = format!("shdw{n}");
        let fx = source(&token, r#"dist="38100" dir="2700000""#);
        assert!(!fx.is_empty());
        let xml = saved(&fx);
        assert_eq!(xml.children_named("outerShdw").count(), 0);
        let preset = xml.child("prstShdw").unwrap();
        assert_eq!(preset.attr("prst"), Some(token.as_str()));
        assert_eq!(preset.attr("dist"), Some("38100"));
        assert_eq!(preset.attr("dir"), Some("2700000"));
        let color = preset.child("schemeClr").unwrap();
        assert_eq!(color.attr("val"), Some("accent2"));
        let transforms: Vec<_> = color.elements().map(|e| (e.local(), e.attr("val"))).collect();
        assert_eq!(transforms, [("alpha", Some("65000")), ("alphaMod", Some("80000")), ("alphaOff", Some("1000"))]);
    }
}

#[test]
fn direct_shadow_edits_and_removal_replace_retained_preset() {
    let original = source("shdw14", r#"dist="38100" dir="2700000""#);
    for change in 0..3 {
        let mut fx = original.clone();
        match change {
            0 => fx.outer_shadow.as_mut().unwrap().dist = 6.0,
            1 => fx.outer_shadow.as_mut().unwrap().color.mods.clear(),
            _ => fx.outer_shadow = None,
        }
        let xml = saved(&fx);
        assert_eq!(xml.children_named("prstShdw").count(), 0);
        assert_eq!(xml.children_named("outerShdw").count(), usize::from(change != 2));
        if change == 0 {
            assert_eq!(xml.child("outerShdw").unwrap().attr("dist"), Some("76200"));
        }
    }
}

#[test]
fn invalid_preset_tokens_are_not_coerced_into_shadows() {
    for token in ["", "shdw0", "shdw21", "shdw01", "SHDW1", "shdw1junk"] {
        let fx = source(token, "");
        assert!(fx.preset_shadow.is_none());
        assert!(fx.outer_shadow.is_none());
        let xml = saved(&fx);
        assert_eq!(xml.elements().count(), 0);
    }
}

#[test]
fn preset_numbers_use_existing_safe_conversions() {
    for numbers in ["", r#"dist="NaN" dir="Infinity""#, r#"dist="-38100" dir="-5400000""#] {
        let xml = saved(&source("shdw20", numbers));
        let preset = xml.child("prstShdw").unwrap();
        assert_eq!(preset.attr("dist"), Some("0"));
        let dir = if numbers.contains("-5400000") { "16200000" } else { "0" };
        assert_eq!(preset.attr("dir"), Some(dir));
        assert_eq!(xml.children_named("outerShdw").count(), 0);
    }
}
