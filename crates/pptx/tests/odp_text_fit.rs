//! Text-box autofit (ODF 1.3 Part 3 §20.89 `draw:auto-grow-height`, §20.110 `draw:fit-to-size`),
//! text direction (§20.404 `style:writing-mode`) and horizontal centring (§20.121
//! `draw:textarea-horizontal-align`) open from `.odp` and survive Save As `.odp`.

use std::io::{Cursor, Read};
use std::sync::Arc;

use deckcraft_geom::Xfrm;
use deckcraft_model::text::{AutoFit, BodyProps, TextBody, TextDir};
use deckcraft_model::{LayoutType, Presentation, Shape, ShapeId, defaults};
use deckcraft_pptx::odp_write::export_odp;

fn deck(body: BodyProps) -> Presentation {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let mut slide = defaults::new_slide(&mut p, layout).expect("slide");
    let id = ShapeId(p.alloc_id().expect("id"));
    let mut text = TextBody::from_text("A box of text");
    text.body = body;
    slide.shapes.push(Shape {
        id,
        name: "Box".into(),
        xfrm: Some(Xfrm::new(40.0, 40.0, 300.0, 120.0)),
        text_box: true,
        text: Some(text),
        ..Default::default()
    });
    p.slides.push(Arc::new(slide));
    p
}

fn body_after_round_trip(body: BodyProps) -> (BodyProps, String) {
    let bytes = export_odp(&deck(body)).expect("export");
    let mut zip = zip::ZipArchive::new(Cursor::new(&bytes)).expect("zip");
    let mut content = String::new();
    zip.by_name("content.xml").expect("content").read_to_string(&mut content).expect("read");
    let back = deckcraft_pptx::import_odp(&bytes).expect("import");
    let shape = back.slides[0].shapes.iter().find(|s| s.text.is_some()).expect("text shape");
    (shape.text.as_ref().expect("text").body.clone(), content)
}

#[test]
fn resize_shape_to_fit_text_round_trips() {
    let (b, xml) = body_after_round_trip(BodyProps { autofit: Some(AutoFit::Shape), ..Default::default() });
    assert!(xml.contains("draw:auto-grow-height=\"true\""), "{xml}");
    assert_eq!(b.autofit, Some(AutoFit::Shape));
}

#[test]
fn shrink_text_on_overflow_round_trips() {
    let (b, xml) =
        body_after_round_trip(BodyProps { autofit: Some(AutoFit::Shrink { font_scale: Some(0.8), line_reduction: 0.1 }), ..Default::default() });
    assert!(xml.contains("draw:fit-to-size=\"shrink-to-fit\""), "{xml}");
    assert!(!xml.contains("draw:auto-grow-height=\"true\""), "{xml}");
    assert!(matches!(b.autofit, Some(AutoFit::Shrink { .. })), "{:?}", b.autofit);
}

#[test]
fn no_autofit_stays_off() {
    let (b, _) = body_after_round_trip(BodyProps { autofit: Some(AutoFit::None), ..Default::default() });
    assert!(!matches!(b.autofit, Some(AutoFit::Shape | AutoFit::Shrink { .. })), "{:?}", b.autofit);
}

#[test]
fn vertical_text_round_trips_as_top_to_bottom_writing() {
    let (b, xml) = body_after_round_trip(BodyProps { vert: Some(TextDir::EaVertical), ..Default::default() });
    assert!(xml.contains("style:writing-mode=\"tb-rl\""), "{xml}");
    assert_eq!(b.vert, Some(TextDir::EaVertical));
    let (b, xml) = body_after_round_trip(BodyProps { vert: Some(TextDir::MongolianVertical), ..Default::default() });
    assert!(xml.contains("style:writing-mode=\"tb-lr\""), "{xml}");
    assert_eq!(b.vert, Some(TextDir::MongolianVertical));
}

#[test]
fn horizontal_text_writes_no_writing_mode() {
    let (b, xml) = body_after_round_trip(BodyProps::default());
    assert!(!xml.contains("style:writing-mode=\"tb-"), "{xml}");
    assert!(!matches!(b.vert, Some(TextDir::EaVertical | TextDir::MongolianVertical | TextDir::Vertical)));
}

#[test]
fn centred_text_area_opens_centred() {
    let (b, _) = body_after_round_trip(BodyProps { anchor_ctr: Some(true), ..Default::default() });
    assert_eq!(b.anchor_ctr, Some(true));
}
