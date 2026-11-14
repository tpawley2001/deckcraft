//! The text body's own camera (`bodyPr` `scene3d` camera `rot lat`, ECMA-376 Part 1 §21.1.2.1.1,
//! §20.1.5.5, §20.1.5.11, §20.1.5.12) turns the text as a flat object about the centre of its
//! laid-out block (top of the first line to the bottom of the last), not the text rect's centre.
//! Measured on PowerPoint's PDF of a top-anchored body placeholder tilted lat 30°: line pitch × 0.87
//! with the block's centre unmoved, so the text stays near the top of its box.
#![allow(clippy::unwrap_used)]

use super::{Image, RENDERER, RenderOpts};
use deckcraft_color::Rgba;
use deckcraft_model::style::{ColorRef, Fill};
use deckcraft_model::text::{Anchor, TextBody};
use deckcraft_model::{Presentation, Shape, ShapeId, Xfrm};

const TILT: &str = r#"<a:scene3d><a:camera prst="orthographicFront"><a:rot lat="1800000" lon="0" rev="0"/></a:camera><a:lightRig rig="threePt" dir="t"/></a:scene3d>"#;
const LAT0: &str =
    r#"<a:scene3d><a:camera prst="orthographicFront"><a:rot lat="0" lon="0" rev="0"/></a:camera><a:lightRig rig="threePt" dir="t"/></a:scene3d>"#;
const NO_ROT: &str = r#"<a:scene3d><a:camera prst="orthographicFront"/><a:lightRig rig="threePt" dir="t"/></a:scene3d>"#;
const EXTRUDED: &str = r#"<a:scene3d><a:camera prst="orthographicFront"><a:rot lat="1800000" lon="0" rev="0"/></a:camera><a:lightRig rig="threePt" dir="t"/></a:scene3d><a:sp3d extrusionH="127000"/>"#;

const COS30: f64 = 0.866_025_403_784_438_6;

/// A text box at (100, 100) pt, 500 × 300 pt, default insets, `lines` paragraphs of black 40 pt
/// "HHHH" anchored `anchor`, with `raw3d` as its body's 3-D.
fn deck(anchor: Anchor, lines: usize, raw3d: Option<&str>) -> Presentation {
    let mut t = TextBody::from_text(&vec!["HHHH"; lines].join("\n"));
    for p in &mut t.paragraphs {
        for r in &mut p.runs {
            r.props.size = Some(40.0);
            r.props.fill = Some(Fill::solid(ColorRef::rgb(Rgba::BLACK)));
        }
    }
    t.body.anchor = Some(anchor);
    t.body.raw3d = raw3d.map(str::to_string);
    let s = Shape { id: ShapeId(901), xfrm: Some(Xfrm::new(100.0, 100.0, 500.0, 300.0)), text_box: true, text: Some(t), ..Default::default() };
    let mut p = Presentation::default();
    std::sync::Arc::make_mut(&mut p.slides[0]).shapes = vec![s];
    p
}

fn render(p: &Presentation) -> Image {
    RENDERER.with(|r| r.borrow_mut().slide(p, &p.slides[0], 0, &RenderOpts { scale: 1.0, ..Default::default() }))
}

/// First and last row (pt, bottom exclusive) holding a pixel that passes `hit`, across the box.
fn rows(img: &Image, hit: impl Fn([u8; 4]) -> bool) -> (f64, f64) {
    let ys: Vec<u32> = (0..img.height.min(540)).filter(|&y| (100..600u32).any(|x| hit(img.pixel(x, y)))).collect();
    assert!(!ys.is_empty(), "the text is drawn");
    (f64::from(*ys.first().unwrap()), f64::from(*ys.last().unwrap()) + 1.0)
}

fn ink(p: &Presentation) -> (f64, f64) {
    rows(&render(p), |c| c[0] < 100 && c[1] < 100 && c[2] < 100)
}

fn mid(r: (f64, f64)) -> f64 {
    (r.0 + r.1) / 2.0
}

#[test]
fn tilted_one_line_top_anchored_stays_put() {
    let flat = ink(&deck(Anchor::Top, 1, None));
    let tilt = ink(&deck(Anchor::Top, 1, Some(TILT)));
    assert!((mid(tilt) - mid(flat)).abs() <= 1.5, "centre {tilt:?} vs flat {flat:?}: not pulled towards the box centre (250)");
    let ratio = (tilt.1 - tilt.0) / (flat.1 - flat.0);
    assert!((ratio - COS30).abs() <= 0.06, "height ratio {ratio:.3}, want cos 30");
}

#[test]
fn tilted_three_lines_top_anchored_turn_about_the_block() {
    let flat_p = deck(Anchor::Top, 3, None);
    let flat = ink(&flat_p);
    let tilt = ink(&deck(Anchor::Top, 3, Some(TILT)));
    // The laid-out block's centre (line boxes, not ink).
    let rctx = deckcraft_model::resolve::Ctx::for_slide(&flat_p, &flat_p.slides[0]).unwrap();
    let s = &flat_p.slides[0].shapes[0];
    let tr = kurbo::Rect::new(100.0 + 7.2, 100.0 + 3.6, 600.0 - 7.2, 400.0 - 3.6);
    let l = deckcraft_text::layout(
        &rctx,
        s,
        s.text.as_ref().unwrap(),
        &deckcraft_text::Opts { rect: tr, fields: &deckcraft_text::NoFields, prompt_color: None, no_shrink: false },
    );
    let block = crate::text_draw::text_block_rect(&l, tr);
    let c = block.center().y;
    let want = c - (c - flat.0) * COS30;
    assert!((tilt.0 - want).abs() <= 2.0, "first ink top {} vs block-centre pivot {want:.1} (flat {flat:?})", tilt.0);
    let rect_pivot = tr.center().y - (tr.center().y - flat.0) * COS30;
    assert!(rect_pivot - tilt.0 >= 8.0, "top {} not pushed down to the rect-centre pivot's {rect_pivot:.1}", tilt.0);
}

#[test]
fn tilted_three_lines_bottom_anchored_stay_at_the_bottom() {
    let flat = ink(&deck(Anchor::Bottom, 3, None));
    let tilt = ink(&deck(Anchor::Bottom, 3, Some(TILT)));
    assert!((mid(tilt) - mid(flat)).abs() <= 1.5, "centre {tilt:?} vs flat {flat:?}");
}

#[test]
fn tilted_three_lines_centred_unchanged() {
    let flat = ink(&deck(Anchor::Middle, 3, None));
    let tilt = ink(&deck(Anchor::Middle, 3, Some(TILT)));
    assert!((mid(tilt) - mid(flat)).abs() <= 2.0, "centre {tilt:?} vs flat {flat:?}");
    let ratio = (tilt.1 - tilt.0) / (flat.1 - flat.0);
    assert!((ratio - COS30).abs() <= 0.03, "height ratio {ratio:.3}, want cos 30");
}

#[test]
fn tilted_extrusion_stays_under_the_face() {
    let face = ink(&deck(Anchor::Top, 3, Some(TILT)));
    let all = rows(&render(&deck(Anchor::Top, 3, Some(EXTRUDED))), |c| c != [255, 255, 255, 255]);
    assert!(all.0 >= face.0 - 6.0 && all.0 <= face.0 + 1.0, "extrusion top {all:?} vs face {face:?}");
    assert!(all.1 <= face.1 + 6.0 && all.1 >= face.1 - 1.0, "extrusion bottom {all:?} vs face {face:?}");
}

#[test]
fn untilted_camera_draws_flat() {
    let flat = ink(&deck(Anchor::Top, 3, None));
    assert_eq!(ink(&deck(Anchor::Top, 3, Some(NO_ROT))), flat);
    assert_eq!(ink(&deck(Anchor::Top, 3, Some(LAT0))), flat);
}
