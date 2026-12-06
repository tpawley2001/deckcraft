//! OpenDocument (.odp): the entrance, exit and motion-path effects written as an ODF main sequence
//! are read back when the file is opened, with their order, timing, targets and wipe direction.

use deckcraft_geom::Xfrm;
use deckcraft_model::anim::{AnimClass, AnimStart, Animation};
use deckcraft_model::{ColorRef, Fill, LayoutType, Presentation, Rgba, Shape, ShapeId, Slide, defaults};

fn rect(p: &mut Presentation, name: &str, x: f64) -> Shape {
    let id = ShapeId(p.alloc_id().expect("id"));
    let mut s = Shape { id, name: name.into(), xfrm: Some(Xfrm { x, y: 100.0, w: 120.0, h: 80.0, ..Default::default() }), ..Default::default() };
    s.fill = Some(Fill::Solid { color: ColorRef::rgb(Rgba::rgb(0x2e, 0x6f, 0xd8)) });
    s
}

fn blank(p: &mut Presentation) -> Slide {
    let layout = defaults::layout_of_kind(p, LayoutType::Blank).unwrap_or_default();
    defaults::new_slide(p, layout).expect("slide")
}

fn deck() -> Presentation {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let mut s = blank(&mut p);
    let (a, b, c) = (rect(&mut p, "A", 40.0), rect(&mut p, "B", 220.0), rect(&mut p, "C", 400.0));
    let anim = |shape: &Shape, class, effect: &str, option: &str, start, delay_ms, duration_ms| Animation {
        shape: shape.id,
        class,
        effect: effect.into(),
        option: option.into(),
        start,
        delay_ms,
        duration_ms,
        ..Default::default()
    };
    s.animations = vec![
        anim(&a, AnimClass::Entrance, "fade", "", AnimStart::OnClick, 0, 500),
        anim(&b, AnimClass::Entrance, "wipe", "b", AnimStart::WithPrevious, 250, 750),
        Animation { path: Some("M 0 0 L 0.25 0 E".into()), ..anim(&c, AnimClass::Path, "customPath", "", AnimStart::AfterPrevious, 0, 2000) },
        anim(&a, AnimClass::Exit, "fadeOut", "", AnimStart::OnClick, 0, 500),
    ];
    s.shapes = vec![a, b, c];
    p.slides.push(s.into());
    let plain = blank(&mut p);
    p.slides.push(plain.into());
    p
}

fn name_of(s: &Slide, id: ShapeId) -> String {
    s.shapes.iter().find(|sh| sh.id == id).map(|sh| sh.name.clone()).unwrap_or_default()
}

#[test]
fn main_sequence_effects_open_from_odp() {
    let bytes = deckcraft_pptx::odp_write::export_odp(&deck()).expect("export");
    let back = deckcraft_pptx::import_odp(&bytes).expect("import");
    let s = &back.slides[0];
    let got: Vec<_> = s.animations.iter().map(|a| (name_of(s, a.shape), a.class, a.effect.as_str(), a.start, a.delay_ms, a.duration_ms)).collect();
    assert_eq!(got.len(), 4, "{got:?}");
    assert_eq!(got[0], ("A".to_string(), AnimClass::Entrance, "fade", AnimStart::OnClick, 0, 500));
    assert_eq!(got[1], ("B".to_string(), AnimClass::Entrance, "wipe", AnimStart::WithPrevious, 250, 750));
    assert_eq!((got[2].0.as_str(), got[2].1, got[2].3, got[2].5), ("C", AnimClass::Path, AnimStart::AfterPrevious, 2000));
    assert_eq!(got[3], ("A".to_string(), AnimClass::Exit, "fadeOut", AnimStart::OnClick, 0, 500));
    assert_eq!(s.animations[1].option, "b", "the wipe keeps its direction");
    let path = s.animations[2].path.as_deref().unwrap_or("");
    assert!(path.starts_with("M 0 0 L 0.25 0"), "motion path {path:?}");
}

#[test]
fn a_slide_without_effects_opens_without_any() {
    let bytes = deckcraft_pptx::odp_write::export_odp(&deck()).expect("export");
    let back = deckcraft_pptx::import_odp(&bytes).expect("import");
    assert!(back.slides[1].animations.is_empty());
}
