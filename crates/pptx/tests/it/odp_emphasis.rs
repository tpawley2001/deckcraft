//! OpenDocument (.odp): Spin, Grow/Shrink, Transparency and Fill Color emphasis effects are written
//! to the ODF main sequence and read back with their amount, direction and colour.

use deckcraft_geom::Xfrm;
use deckcraft_model::anim::{AnimClass, AnimStart, Animation};
use deckcraft_model::{ColorRef, Fill, LayoutType, Presentation, Rgba, Shape, ShapeId, Slide, defaults};

fn rect(p: &mut Presentation, name: &str, x: f64) -> Shape {
    let id = ShapeId(p.alloc_id().expect("id"));
    let mut s = Shape { id, name: name.into(), xfrm: Some(Xfrm { x, y: 100.0, w: 120.0, h: 80.0, ..Default::default() }), ..Default::default() };
    s.fill = Some(Fill::Solid { color: ColorRef::rgb(Rgba::rgb(0x2e, 0x6f, 0xd8)) });
    s
}

fn emph(shape: &Shape, effect: &str, option: &str, start: AnimStart, duration_ms: u32) -> Animation {
    Animation { shape: shape.id, class: AnimClass::Emphasis, effect: effect.into(), option: option.into(), start, duration_ms, ..Default::default() }
}

fn deck() -> Presentation {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&mut p, LayoutType::Blank).unwrap_or_default();
    let mut s: Slide = defaults::new_slide(&mut p, layout).expect("slide");
    let a = rect(&mut p, "A", 40.0);
    let b = rect(&mut p, "B", 220.0);
    let c = rect(&mut p, "C", 400.0);
    s.animations = vec![
        Animation { amount: Some(360.0), ..emph(&a, "spin", "clockwise", AnimStart::OnClick, 2000) },
        Animation { amount: Some(90.0), ..emph(&b, "spin", "counterClockwise", AnimStart::WithPrevious, 1000) },
        Animation { amount: Some(1.5), ..emph(&a, "growShrink", "horz", AnimStart::OnClick, 2000) },
        Animation { amount: Some(0.75), ..emph(&c, "transparency", "", AnimStart::AfterPrevious, 500) },
        Animation { color: Some(ColorRef::rgb(Rgba::rgb(0xff, 0x00, 0x00))), ..emph(&b, "fillColor", "", AnimStart::OnClick, 2000) },
    ];
    s.shapes = vec![a, b, c];
    p.slides.push(s.into());
    p
}

fn round_trip() -> Slide {
    let bytes = deckcraft_pptx::odp_write::export_odp(&deck()).expect("export");
    let back = deckcraft_pptx::import_odp(&bytes).expect("import");
    (*back.slides[0]).clone()
}

fn name_of(s: &Slide, id: ShapeId) -> String {
    s.shapes.iter().find(|sh| sh.id == id).map(|sh| sh.name.clone()).unwrap_or_default()
}

#[test]
fn emphasis_effects_survive_odp_in_order() {
    let s = round_trip();
    let got: Vec<_> = s.animations.iter().map(|a| (name_of(&s, a.shape), a.class, a.effect.clone(), a.start, a.duration_ms)).collect();
    let want = vec![
        ("A".to_string(), AnimClass::Emphasis, "spin".to_string(), AnimStart::OnClick, 2000),
        ("B".to_string(), AnimClass::Emphasis, "spin".to_string(), AnimStart::WithPrevious, 1000),
        ("A".to_string(), AnimClass::Emphasis, "growShrink".to_string(), AnimStart::OnClick, 2000),
        ("C".to_string(), AnimClass::Emphasis, "transparency".to_string(), AnimStart::AfterPrevious, 500),
        ("B".to_string(), AnimClass::Emphasis, "fillColor".to_string(), AnimStart::OnClick, 2000),
    ];
    assert_eq!(got, want);
}

#[test]
fn spin_keeps_degrees_and_direction() {
    let s = round_trip();
    assert_eq!((s.animations[0].option.as_str(), s.animations[0].amount), ("clockwise", Some(360.0)));
    assert_eq!((s.animations[1].option.as_str(), s.animations[1].amount), ("counterClockwise", Some(90.0)));
}

#[test]
fn grow_shrink_keeps_scale_and_axis() {
    let s = round_trip();
    assert_eq!(s.animations[2].option, "horz");
    let amt = s.animations[2].amount.expect("scale");
    assert!((amt - 1.5).abs() < 1e-6, "{amt}");
}

#[test]
fn transparency_and_fill_colour_keep_their_values() {
    let s = round_trip();
    let t = s.animations[3].amount.expect("transparency");
    assert!((t - 0.75).abs() < 1e-6, "{t}");
    assert_eq!(s.animations[4].color, Some(ColorRef::rgb(Rgba::rgb(0xff, 0x00, 0x00))));
}

#[test]
fn unsupported_emphasis_is_still_dropped_not_remapped() {
    let mut p = deck();
    let a = p.slides[0].shapes[0].clone();
    std::sync::Arc::make_mut(&mut p.slides[0]).animations = vec![emph(&a, "teeter", "", AnimStart::OnClick, 1000)];
    let bytes = deckcraft_pptx::odp_write::export_odp(&p).expect("export");
    let back = deckcraft_pptx::import_odp(&bytes).expect("import");
    assert!(back.slides[0].animations.is_empty());
}
