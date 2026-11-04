//! The flat front face of a bevelled 3-D shape (`a:scene3d` + `a:sp3d`, ECMA-376 Part 1, 20.1.5)
//! under the `chilly` light rig, lit as PowerPoint lights it. Expected colours were measured from
//! PowerPoint's own PDF export (flat areas inside the bevel, on a white slide).

use deckcraft_color::Rgba;
use deckcraft_model::style::{Fill, Line};
use deckcraft_model::{ColorRef, Effects, Presentation, Shape, ShapeId, Xfrm};
use deckcraft_render::{RenderOpts, render_slide};

const POWDER: &str = r#"<a:scene3d><a:camera prst="orthographicFront"/><a:lightRig rig="chilly" dir="t"/></a:scene3d><a:sp3d prstMaterial="translucentPowder"><a:bevelT w="127000" h="25400" prst="softRound"/></a:sp3d>"#;
const DK_EDGE: &str = r#"<a:scene3d><a:camera prst="orthographicFront"/><a:lightRig rig="chilly" dir="t"/></a:scene3d><a:sp3d extrusionH="1700" prstMaterial="dkEdge"><a:bevelT w="25400" h="6350" prst="softRound"/><a:bevelB w="0" h="0" prst="convex"/></a:sp3d>"#;
const THREE_PT: &str = r#"<a:scene3d><a:camera prst="orthographicFront"/><a:lightRig rig="threePt" dir="t"/></a:scene3d><a:sp3d><a:bevelT w="127000" h="25400" prst="softRound"/></a:sp3d>"#;

/// Centre pixel of a 240 x 120 pt rectangle filled with `fill` and carrying `raw3d`, on a white slide.
fn face(fill: Rgba, raw3d: &str) -> [u8; 3] {
    let mut p = Presentation::default();
    let shape = Shape {
        id: ShapeId(1),
        xfrm: Some(Xfrm::new(100.0, 100.0, 240.0, 120.0)),
        fill: Some(Fill::solid(ColorRef::rgb(fill))),
        line: Some(Line { fill: Some(Fill::None), ..Default::default() }),
        effects: Some(Effects { raw3d: Some(raw3d.to_string()), ..Default::default() }),
        ..Default::default()
    };
    std::sync::Arc::make_mut(&mut p.slides[0]).shapes = vec![shape];
    let img = render_slide(&p, 0, &RenderOpts { scale: 1.0, ..Default::default() });
    let px = img.pixel(220, 160);
    [px[0], px[1], px[2]]
}

fn assert_near(got: [u8; 3], want: [u8; 3], tol: i32, what: &str) {
    assert!(got.iter().zip(want).all(|(&g, w)| (i32::from(g) - i32::from(w)).abs() <= tol), "{what}: got {got:?}, want {want:?}");
}

#[test]
fn translucent_powder_front_faces_match_powerpoint() {
    for (fill, want) in
        [((79, 129, 189), [132, 167, 214]), ((0, 176, 80), [78, 199, 135]), ((146, 208, 80), [178, 222, 135]), ((255, 102, 0), [252, 148, 78])]
    {
        let got = face(Rgba::rgb(fill.0, fill.1, fill.2), POWDER);
        assert_near(got, want, 4, &format!("chilly translucentPowder front face of {fill:?}"));
    }
}

#[test]
fn dark_edge_front_face_matches_powerpoint() {
    let got = face(Rgba::rgba(208, 227, 234, 230), DK_EDGE);
    assert_near(got, [210, 225, 243], 4, "chilly dkEdge front face of (208,227,234) at 90% over white");
}

#[test]
fn three_point_matte_front_face_is_unchanged() {
    // The measured three-point matte formula: c * (0.453 + 0.731 * sin 45deg) + 14.7.
    let got = face(Rgba::rgb(100, 150, 200), THREE_PT);
    assert_near(got, [112, 160, 209], 2, "threePt matte front face");
}
