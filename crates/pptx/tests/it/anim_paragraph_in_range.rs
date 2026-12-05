//! A paragraph animation's `p:pRg` (ECMA-376 Part 1 §19.5.56) must name a paragraph the shape has;
//! Office requires st == end < paragraph count. A dangling index is written on the whole shape.

use std::io::{Cursor, Read};

use deckcraft_geom::Xfrm;
use deckcraft_model::anim::{AnimClass, Animation};
use deckcraft_model::{Presentation, Shape, ShapeId, TextBody, defaults};

fn deck(text: Option<&str>, paragraph: u32) -> Presentation {
    let mut p = defaults::new_presentation(None);
    let id = ShapeId(p.alloc_id().expect("id"));
    let shape =
        Shape { id, name: "Box".into(), xfrm: Some(Xfrm::new(10.0, 10.0, 200.0, 100.0)), text: text.map(TextBody::from_text), ..Default::default() };
    let sl = std::sync::Arc::make_mut(&mut p.slides[0]);
    sl.shapes = vec![shape];
    sl.animations.push(Animation {
        shape: id,
        class: AnimClass::Entrance,
        effect: "fade".into(),
        duration_ms: 500,
        paragraph: Some(paragraph),
        ..Default::default()
    });
    p
}

fn slide_xml(p: &Presentation) -> String {
    let mut z = zip::ZipArchive::new(Cursor::new(deckcraft_pptx::export(p).expect("export"))).expect("zip");
    let mut s = String::new();
    z.by_name("ppt/slides/slide1.xml").expect("slide").read_to_string(&mut s).expect("read");
    s
}

#[test]
fn valid_paragraph_keeps_its_range() {
    let xml = slide_xml(&deck(Some("First\nSecond"), 1));
    assert!(xml.contains(r#"<p:pRg st="1" end="1"/>"#), "{xml}");
}

#[test]
fn paragraph_past_the_end_targets_the_whole_shape() {
    let xml = slide_xml(&deck(Some("First\nSecond"), 4));
    assert!(xml.contains("<p:spTgt spid="), "effect must still be written: {xml}");
    assert!(!xml.contains("p:pRg"), "dangling paragraph range written: {xml}");
    assert!(!xml.contains(r#"build="p""#), "whole-shape effect must not be a paragraph build: {xml}");
}

#[test]
fn paragraph_on_a_shape_without_text_targets_the_whole_shape() {
    let xml = slide_xml(&deck(None, 0));
    assert!(xml.contains("<p:spTgt spid="), "effect must still be written: {xml}");
    assert!(!xml.contains("p:pRg"), "paragraph range on a shape with no text: {xml}");
}

#[test]
fn dangling_paragraph_reopens_as_a_whole_shape_effect() {
    let p = deck(Some("First\nSecond"), 4);
    let q = deckcraft_pptx::import(&deckcraft_pptx::export(&p).expect("export")).expect("import");
    let a = &q.slides[0].animations;
    assert_eq!(a.len(), 1);
    assert_eq!(a[0].paragraph, None);
}
