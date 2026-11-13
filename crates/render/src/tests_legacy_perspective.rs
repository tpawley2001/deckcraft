//! Legacy 3-D perspective cameras (`legacyPerspectiveFront` with its own `a:rot`, as turned .ppt
//! 3-D shapes and WordArt import) drawn in true perspective: the near end of a turned shape is
//! larger than the far end, with the extrusion's sides showing past the face.

use super::{Image, RenderOpts, render_slide};
use crate::legacy3d;
use deckcraft_color::Rgba;
use deckcraft_model::style::{Fill, Line};
use deckcraft_model::text::TextBody;
use deckcraft_model::{ColorRef, Effects, Presentation, Shape, ShapeId, Xfrm};
use kurbo::{Point, Rect};

/// 18° about both axes, as the .ppt import writes a shape turned 18° about both, in perspective,
/// 36 pt deep.
const TURNED: &str = r#"<a:scene3d><a:camera prst="legacyPerspectiveFront"><a:rot lat="1080000" lon="20520000" rev="0"/></a:camera><a:lightRig rig="legacyFlat3" dir="t"/></a:scene3d><a:sp3d extrusionH="457200"/>"#;

const BLUE: Rgba = Rgba::rgb(0x20, 0x40, 0xC0);

fn deck(shape: Shape) -> Presentation {
    let mut p = Presentation::default();
    std::sync::Arc::make_mut(&mut p.slides[0]).shapes = vec![shape];
    p
}

fn rectangle(raw3d: Option<&str>) -> Image {
    let shape = Shape {
        id: ShapeId(1),
        xfrm: Some(Xfrm::new(200.0, 200.0, 200.0, 100.0)),
        fill: Some(Fill::solid(ColorRef::rgb(BLUE))),
        line: Some(Line { fill: Some(Fill::None), ..Default::default() }),
        effects: raw3d.map(|r| Effects { raw3d: Some(r.to_string()), ..Default::default() }),
        ..Default::default()
    };
    render_slide(&deck(shape), 0, &RenderOpts { scale: 1.0, ..Default::default() })
}

/// Whether `px` is the colour `face` (within a little antialiasing).
fn near(px: [u8; 4], face: [u8; 4]) -> bool {
    (0..3).all(|i| (i32::from(px[i]) - i32::from(face[i])).abs() < 8)
}

fn is_face(px: [u8; 4]) -> bool {
    near(px, [0x20, 0x40, 0xC0, 255])
}

fn is_white(px: [u8; 4]) -> bool {
    px[0] > 245 && px[1] > 245 && px[2] > 245
}

/// The rows of column `x` where `pred` holds: (first, last).
fn rows(img: &Image, x: u32, pred: impl Fn([u8; 4]) -> bool) -> Option<(u32, u32)> {
    let ys: Vec<u32> = (0..img.height).filter(|&y| pred(img.pixel(x, y))).collect();
    Some((*ys.first()?, *ys.last()?))
}

/// The projected front face corners of the 200 × 100 pt rectangle at (200, 200), on the slide:
/// top-left, top-right, bottom-right, bottom-left.
fn expected_corners() -> [Point; 4] {
    let p = legacy3d::from_raw(TURNED).unwrap();
    let fr = p.frame(Rect::new(0.0, 0.0, 200.0, 100.0), 1.0).unwrap();
    [(0.0, 0.0), (200.0, 0.0), (200.0, 100.0), (0.0, 100.0)].map(|(x, y)| {
        let q = fr.map(Point::new(x, y));
        Point::new(q.x + 200.0, q.y + 200.0)
    })
}

#[test]
fn legacy_perspective_projected_corners_follow_the_formula() {
    // Rotation as `camera::project3` turns it (lat −18°, lon +18° after `a:rot`'s flip), then a
    // perspective divide from an eye `legacy3d::EYE` points in front of the centre.
    let (a, b) = ((-18f64).to_radians(), 18f64.to_radians());
    let project = |x: f64, y: f64| {
        let (x1, z1) = (x * b.cos(), -x * b.sin());
        let (y2, z2) = (y * a.cos() - z1 * a.sin(), y * a.sin() + z1 * a.cos());
        let s = legacy3d::EYE / (legacy3d::EYE - z2);
        Point::new(300.0 + x1 * s, 250.0 + y2 * s)
    };
    let want = [project(-100.0, -50.0), project(100.0, -50.0), project(100.0, 50.0), project(-100.0, 50.0)];
    for (g, w) in expected_corners().iter().zip(want) {
        assert!((*g - w).hypot() < 1e-9, "{g:?} vs {w:?}");
    }
}

#[test]
fn legacy_perspective_rectangle_is_drawn_in_perspective() {
    let img = rectangle(Some(TURNED));
    // The face as a 3-D shape's front face is lit: its colour at the centre, which stays put.
    let face = img.pixel(300, 250);
    let is_face = |px: [u8; 4]| near(px, face);
    let [tl, tr, br, bl] = expected_corners();
    let (left, right) = ((bl - tl).hypot(), (br - tr).hypot());
    assert!(left > right * 1.1, "the near (left) edge is taller: {left} vs {right}");
    // Measured just inside each edge: the face's height there is the projected edge's.
    let at = |x: f64| rows(&img, x.round() as u32, is_face).map(|(a, b)| f64::from(b - a + 1)).unwrap_or(0.0);
    let (lx, rx) = ((tl.x.max(bl.x)) + 3.0, (tr.x.min(br.x)) - 3.0);
    let (lh, rh) = (at(lx), at(rx));
    assert!(lh > rh * 1.1, "left {lh} vs right {rh}: not an axis-aligned rectangle");
    assert!((lh - left).abs() < 6.0 && (rh - right).abs() < 6.0, "measured {lh}/{rh}, projected {left}/{right}");
    // The extrusion's sides: shaded pixels that are neither the face nor the slide.
    let sides = (0..img.height).flat_map(|y| (0..img.width).map(move |x| (x, y))).filter(|&(x, y)| {
        let px = img.pixel(x, y);
        !is_face(px) && !is_white(px)
    });
    let n = sides.count();
    assert!(n > 500, "only {n} side pixels");
}

#[test]
fn legacy_perspective_none_draws_the_plain_rectangle() {
    let img = rectangle(None);
    for (x, y, face) in [(201, 201, true), (398, 298, true), (198, 250, false), (402, 250, false), (300, 197, false), (300, 303, false)] {
        assert_eq!(is_face(img.pixel(x, y)), face, "({x}, {y})");
    }
    let non_white = (0..img.height).flat_map(|y| (0..img.width).map(move |x| (x, y))).filter(|&(x, y)| !is_white(img.pixel(x, y))).count();
    assert!((non_white as i64 - 200 * 100).abs() < 400, "{non_white}");
}

/// The ink rows (dark pixels) over columns `x0..x1`.
fn ink_rows(img: &Image, x0: u32, x1: u32) -> Option<(u32, u32)> {
    let dark = |px: [u8; 4]| px[0] < 100 && px[1] < 100 && px[2] < 100;
    let ys: Vec<u32> = (x0..x1).filter_map(|x| rows(img, x, dark)).flat_map(|(a, b)| [a, b]).collect();
    Some((*ys.iter().min()?, *ys.iter().max()?))
}

#[test]
fn legacy_perspective_word_art_near_end_is_taller_as_powerpoint_draws_it() {
    // A WordArt line in a 610 × 95 pt box turned 18° about both axes in perspective (a 1990s
    // deck's title): PowerPoint's own PDF has its left end about 80 pt tall, its right end about
    // 50 pt, a ratio of about 1.6. Letters of one height, so only the perspective changes them.
    let mut t = TextBody::from_text("HHHHHHHHHHHHHHH");
    for r in &mut t.paragraphs[0].runs {
        r.props.size = Some(66.0);
        r.props.fill = Some(Fill::solid(ColorRef::rgb(Rgba::rgb(0, 0, 0))));
    }
    t.body.wrap = Some(false);
    t.body.inset_l = Some(0.0);
    t.body.inset_r = Some(0.0);
    t.body.raw3d = Some(TURNED.replace("extrusionH=\"457200\"", "extrusionH=\"0\""));
    let shape = Shape { id: ShapeId(1), xfrm: Some(Xfrm::new(55.0, 60.0, 610.0, 95.0)), text_box: true, text: Some(t), ..Default::default() };
    let p = deck(shape);
    let flat_p = {
        let mut q = p.clone();
        if let Some(t) = std::sync::Arc::make_mut(&mut q.slides[0]).shapes[0].text.as_mut() {
            t.body.raw3d = None;
        }
        q
    };
    let img = render_slide(&p, 0, &RenderOpts { scale: 1.0, ..Default::default() });
    let flat = render_slide(&flat_p, 0, &RenderOpts { scale: 1.0, ..Default::default() });
    let dark = |px: [u8; 4]| px[0] < 100;
    let cols: Vec<u32> = (0..img.width).filter(|&x| rows(&img, x, dark).is_some()).collect();
    let (x0, x1) = (*cols.first().unwrap(), *cols.last().unwrap());
    let span = (x1 - x0) / 12;
    let (l, r) = (ink_rows(&img, x0, x0 + span).unwrap(), ink_rows(&img, x1 - span, x1 + 1).unwrap());
    let ratio = f64::from(l.1 - l.0) / f64::from(r.1 - r.0);
    assert!((ratio - 1.6).abs() < 0.3, "left {l:?}, right {r:?}: ratio {ratio}");
    // The baseline rises from left to right; flat, it is level.
    assert!(l.1 > r.1 + 20, "left bottom {} vs right bottom {}", l.1, r.1);
    let fcols: Vec<u32> = (0..flat.width).filter(|&x| rows(&flat, x, dark).is_some()).collect();
    let (f0, f1) = (*fcols.first().unwrap(), *fcols.last().unwrap());
    let fs = (f1 - f0) / 12;
    let (fl, fr) = (ink_rows(&flat, f0, f0 + fs).unwrap(), ink_rows(&flat, f1 - fs, f1 + 1).unwrap());
    assert!(fl.1.abs_diff(fr.1) <= 1 && fl.0.abs_diff(fr.0) <= 1, "flat text is level: {fl:?} {fr:?}");
}
