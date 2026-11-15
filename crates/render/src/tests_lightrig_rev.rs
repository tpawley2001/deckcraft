//! Light rig rotation: `a:lightRig/a:rot rev` revolves the rig about the view axis (ECMA-376 Part 1
//! 20.1.5.9 / 20.1.5.11). Measured on PowerPoint's PDF export of a plastic `relaxedInset` bevel under
//! `threePt dir="t"` with rev = 7500000 (125 deg), channel sums: top band 266 < face 368 < left band 508 <
//! right band 571. The turned rig darkens the top band and makes the right band the brightest; the left band
//! also outshines the face in PowerPoint only through the relaxedInset ridge profile, which is out of scope here.
#![allow(clippy::unwrap_used)]

use super::{RENDERER, RenderOpts};
use deckcraft_color::Rgba;
use deckcraft_model::style::{ColorRef, Fill, Line};
use deckcraft_model::{Effects, Presentation, Shape, ShapeId, Xfrm};

/// A 120 x 60 pt rectangle at (100, 100) filled 4F81BD, no outline, with a 10 pt plastic relaxedInset
/// bevel lit by `threePt dir="t"`, the rig revolved by `rev` (60000ths of a degree; `None`: no `a:rot`).
fn deck(rev: Option<i64>) -> Presentation {
    let rot = rev.map(|r| format!(r#"<a:rot lat="0" lon="0" rev="{r}"/>"#)).unwrap_or_default();
    let raw = format!(
        r#"<a:scene3d><a:camera prst="orthographicFront"/><a:lightRig rig="threePt" dir="t">{rot}</a:lightRig></a:scene3d><a:sp3d prstMaterial="plastic"><a:bevelT w="127000" h="25400" prst="relaxedInset"/></a:sp3d>"#
    );
    let s = Shape {
        id: ShapeId(902),
        xfrm: Some(Xfrm::new(100.0, 100.0, 120.0, 60.0)),
        fill: Some(Fill::solid(ColorRef::rgb(Rgba::rgb(0x4F, 0x81, 0xBD)))),
        line: Some(Line { fill: Some(Fill::None), ..Default::default() }),
        effects: Some(Effects { raw3d: Some(raw), ..Default::default() }),
        ..Default::default()
    };
    let mut p = Presentation::default();
    std::sync::Arc::make_mut(&mut p.slides[0]).shapes = vec![s];
    p
}

/// Brightness (sum of channels) at the face centre and inside the top, left and right bevel bands.
fn samples(p: &Presentation) -> (i32, i32, i32, i32) {
    let img = RENDERER.with(|r| r.borrow_mut().slide(p, &p.slides[0], 0, &RenderOpts { scale: 1.0, ..Default::default() }));
    let lum = |x: u32, y: u32| {
        let px = img.pixel(x, y);
        px[0] as i32 + px[1] as i32 + px[2] as i32
    };
    (lum(160, 130), lum(160, 104), lum(105, 130), lum(215, 130))
}

#[test]
fn revolved_rig_darkens_top_band_and_lights_right_band() {
    let (face, top, left, right) = samples(&deck(Some(7_500_000)));
    assert!(top < face, "rev 125 deg: top band {top} should be darker than the face {face}");
    assert!(right > face, "rev 125 deg: right band {right} should be brighter than the face {face}");
    assert!(right > left, "rev 125 deg: right band {right} should be brighter than the left band {left}");
}

#[test]
fn zero_rev_matches_no_rot() {
    assert_eq!(samples(&deck(Some(0))), samples(&deck(None)));
}

#[test]
fn revolved_rig_differs_from_unrotated() {
    assert_ne!(samples(&deck(Some(7_500_000))), samples(&deck(None)));
}
