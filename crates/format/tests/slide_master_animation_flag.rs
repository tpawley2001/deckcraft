use deckcraft_model::{Slide, defaults};
use std::sync::Arc;

#[test]
fn master_placeholder_animation_flag_survives_json_and_native_saves() {
    for value in [None, Some(false), Some(true)] {
        let mut presentation = defaults::new_presentation(None);
        let slide = Arc::make_mut(presentation.slides.first_mut().expect("default slide"));
        slide.show_master_placeholder_animations = value;
        let original = slide.clone();
        let json = serde_json::to_value(&original).expect("serialize slide");
        assert_eq!(json.get("showMasterPlaceholderAnimations"), value.map(serde_json::Value::Bool).as_ref());
        let decoded: Slide = serde_json::from_value(json).expect("deserialize slide");
        assert_eq!(decoded, original);
        for _ in 0..2 {
            let bytes = deckcraft_format::save(&presentation).expect("native save");
            presentation = deckcraft_format::load(&bytes).expect("native load");
            assert_eq!(presentation.slides.first().expect("retained slide").as_ref(), &original);
        }
    }
}

#[test]
fn older_native_slide_defaults_to_absent_animation_flag() {
    let slide: Slide = serde_json::from_str("{}").expect("legacy slide");
    assert_eq!(slide.show_master_placeholder_animations, None);
}
