//! `p:bg/@bwMode` and `p:bgPr/@shadeToTitle` kept on every background scope.

use std::sync::Arc;

use deckcraft_color::SchemeSlot;
use deckcraft_model::style::Fill;
use deckcraft_model::{Background, ColorRef, Master, Rgba, defaults};

fn fill(bw: Option<&str>, shade: Option<bool>) -> Background {
    Background::Fill { fill: Fill::solid(ColorRef::rgb(Rgba::rgb(0x12, 0x34, 0x56))), bw_mode: bw.map(str::to_string), shade_to_title: shade }
}

fn style_ref(bw: Option<&str>) -> Background {
    Background::Ref { idx: 1003, color: ColorRef::scheme(SchemeSlot::Accent1), bw_mode: bw.map(str::to_string) }
}

#[test]
fn every_scope_keeps_background_metadata() {
    let mut p = defaults::new_presentation(None);
    Arc::make_mut(&mut p.masters[0]).background = Some(style_ref(Some("white")));
    Arc::make_mut(&mut p.masters[0]).layouts[0].background = Some(fill(Some("gray"), Some(false)));
    Arc::make_mut(&mut p.slides[0]).background = Some(fill(None, Some(true)));
    p.handout_master = Some(Arc::new(Master { name: "Handout Master".into(), background: Some(fill(Some("invGray"), None)), ..Default::default() }));
    let mut back = deckcraft_pptx::import(&deckcraft_pptx::export(&p).expect("export")).expect("import");
    back = deckcraft_pptx::import(&deckcraft_pptx::export(&back).expect("export")).expect("import");
    assert_eq!(back.masters[0].background, Some(style_ref(Some("white"))));
    assert_eq!(back.masters[0].layouts[0].background, Some(fill(Some("gray"), Some(false))));
    assert_eq!(back.slides[0].background, Some(fill(None, Some(true))));
    assert_eq!(back.handout_master.as_ref().and_then(|m| m.background.clone()), Some(fill(Some("invGray"), None)));
}

#[test]
fn unknown_bw_mode_is_not_written() {
    let mut p = defaults::new_presentation(None);
    Arc::make_mut(&mut p.slides[0]).background = Some(fill(Some("sepia"), None));
    let back = deckcraft_pptx::import(&deckcraft_pptx::export(&p).expect("export")).expect("import");
    assert_eq!(back.slides[0].background, Some(fill(None, None)));
}

#[test]
fn background_metadata_survives_json() {
    for bg in [fill(Some("black"), Some(true)), fill(None, None), style_ref(Some("ltGray")), style_ref(None)] {
        let json = serde_json::to_string(&bg).expect("json");
        assert_eq!(serde_json::from_str::<Background>(&json).expect("parse"), bg, "{json}");
    }
    // Absent settings stay out of the JSON, so older documents read the same.
    let plain = serde_json::to_string(&fill(None, None)).expect("json");
    assert!(!plain.contains("bwMode") && !plain.contains("shadeToTitle"), "{plain}");
}
