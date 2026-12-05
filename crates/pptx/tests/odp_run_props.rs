//! Run formatting the `.odp` writer saves (ODF 1.3 Part 3 text properties: line-through, underline type,
//! text position, caps, letter spacing, background colour, language) opens again from the `.odp`.

use std::sync::Arc;

use deckcraft_color::Rgba;
use deckcraft_geom::Xfrm;
use deckcraft_model::style::ColorRef;
use deckcraft_model::text::{Caps, RunProps, Strike, TextBody};
use deckcraft_model::{LayoutType, Presentation, Shape, ShapeId, defaults};
use deckcraft_pptx::odp_write::export_odp;

fn round_trip(props: RunProps) -> RunProps {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let mut slide = defaults::new_slide(&mut p, layout).expect("slide");
    let id = ShapeId(p.alloc_id().expect("id"));
    let mut text = TextBody::from_text("Formatted words");
    text.paragraphs[0].runs[0].props = RunProps { size: Some(20.0), ..props };
    slide.shapes.push(Shape {
        id,
        name: "Box".into(),
        xfrm: Some(Xfrm::new(40.0, 40.0, 400.0, 100.0)),
        text_box: true,
        text: Some(text),
        ..Default::default()
    });
    p.slides.push(Arc::new(slide));
    let bytes = export_odp(&p).expect("export");
    let back = deckcraft_pptx::import_odp(&bytes).expect("import");
    let shape = back.slides[0].shapes.iter().find(|s| s.text.is_some()).expect("text shape");
    let run = shape.text.as_ref().expect("text").paragraphs[0].runs.iter().find(|r| r.text.contains("Formatted")).expect("run");
    run.props.clone()
}

#[test]
fn strikethrough_single_and_double() {
    assert_eq!(round_trip(RunProps { strike: Some(Strike::Single), ..Default::default() }).strike, Some(Strike::Single));
    assert_eq!(round_trip(RunProps { strike: Some(Strike::Double), ..Default::default() }).strike, Some(Strike::Double));
}

#[test]
fn double_underline_stays_double() {
    assert_eq!(round_trip(RunProps { underline: Some("dbl".into()), ..Default::default() }).underline.as_deref(), Some("dbl"));
}

#[test]
fn dotted_and_heavy_underlines_keep_their_style() {
    assert_eq!(round_trip(RunProps { underline: Some("dotted".into()), ..Default::default() }).underline.as_deref(), Some("dotted"));
    assert_eq!(round_trip(RunProps { underline: Some("heavy".into()), ..Default::default() }).underline.as_deref(), Some("heavy"));
}

#[test]
fn superscript_and_subscript_offsets() {
    let up = round_trip(RunProps { baseline: Some(0.3), ..Default::default() }).baseline.expect("superscript");
    assert!((up - 0.3).abs() < 0.006, "{up}");
    let down = round_trip(RunProps { baseline: Some(-0.25), ..Default::default() }).baseline.expect("subscript");
    assert!((down + 0.25).abs() < 0.006, "{down}");
}

#[test]
fn all_caps_and_small_caps() {
    assert_eq!(round_trip(RunProps { caps: Some(Caps::All), ..Default::default() }).caps, Some(Caps::All));
    assert_eq!(round_trip(RunProps { caps: Some(Caps::Small), ..Default::default() }).caps, Some(Caps::Small));
}

#[test]
fn character_spacing_in_points() {
    let sp = round_trip(RunProps { spacing: Some(3.0), ..Default::default() }).spacing.expect("spacing");
    // Written in cm with limited precision: within 0.05 pt.
    assert!((sp - 3.0).abs() < 0.05, "{sp}");
    let tight = round_trip(RunProps { spacing: Some(-1.5), ..Default::default() }).spacing.expect("negative spacing");
    assert!(tight < 0.0, "{tight}");
}

#[test]
fn highlight_colour_round_trips() {
    let hl = round_trip(RunProps { highlight: Some(ColorRef::rgb(Rgba::rgb(0xFF, 0xFF, 0x00))), ..Default::default() }).highlight;
    assert_eq!(hl, Some(ColorRef::rgb(Rgba::rgb(0xFF, 0xFF, 0x00))));
}

#[test]
fn plain_run_gets_no_highlight_or_offset() {
    let r = round_trip(RunProps::default());
    assert_eq!(r.highlight, None);
    assert!(r.baseline.is_none_or(|b| b.abs() < 1e-6), "{:?}", r.baseline);
    assert!(!matches!(r.strike, Some(Strike::Single | Strike::Double)));
    assert!(!matches!(r.caps, Some(Caps::All | Caps::Small)));
}

#[test]
fn language_round_trips() {
    assert_eq!(round_trip(RunProps { lang: Some("en-GB".into()), ..Default::default() }).lang.as_deref(), Some("en-GB"));
    assert_eq!(round_trip(RunProps { lang: Some("de-DE".into()), ..Default::default() }).lang.as_deref(), Some("de-DE"));
}
