use std::sync::Arc;

use deckcraft_model::text::{BodyProps, HorizontalOverflow, TextBody, VerticalOverflow};
use deckcraft_model::{Presentation, Shape, Slide};

#[test]
fn overflow_and_origin_survive_json_and_native_saves() {
    for vert in [None, Some(VerticalOverflow::Overflow), Some(VerticalOverflow::Ellipsis), Some(VerticalOverflow::Clip)] {
        for horz in [None, Some(HorizontalOverflow::Overflow), Some(HorizontalOverflow::Clip)] {
            for origin in [None, Some(false), Some(true)] {
                let body = BodyProps { vert_overflow: vert, horz_overflow: horz, from_word_art: origin, ..Default::default() };
                let json = serde_json::to_vec(&body).expect("serialize body properties");
                assert_eq!(serde_json::from_slice::<BodyProps>(&json).expect("deserialize body properties"), body);
                let shape = Shape { text: Some(TextBody { body: body.clone(), ..TextBody::from_text("Neighbor text") }), ..Default::default() };
                let slide = Slide { shapes: vec![shape, Shape::default()], ..Default::default() };
                let mut p = Presentation { slides: vec![Arc::new(slide)], ..Default::default() };
                deckcraft_format::repair(&mut p);
                let bytes = deckcraft_format::save(&p).expect("native save");
                let restored = deckcraft_format::load(&bytes).expect("native load");
                assert_eq!(restored, p);
            }
        }
    }
    let old: BodyProps = serde_json::from_str("{}").expect("older body properties");
    assert_eq!(old, BodyProps::default());
}

#[test]
fn optional_body_values_inherit_without_overriding_explicit_values() {
    let parent = BodyProps {
        vert_overflow: Some(VerticalOverflow::Ellipsis),
        horz_overflow: Some(HorizontalOverflow::Clip),
        from_word_art: Some(true),
        ..Default::default()
    };
    let mut absent = BodyProps::default();
    absent.inherit(&parent);
    assert_eq!(absent, parent);
    let explicit = BodyProps {
        vert_overflow: Some(VerticalOverflow::Overflow),
        horz_overflow: Some(HorizontalOverflow::Overflow),
        from_word_art: Some(false),
        ..Default::default()
    };
    let mut child = explicit.clone();
    child.inherit(&parent);
    assert_eq!(child, explicit);
    let mut partial = BodyProps { from_word_art: Some(false), ..Default::default() };
    partial.inherit(&parent);
    assert_eq!(partial, BodyProps { from_word_art: Some(false), ..parent });
}
