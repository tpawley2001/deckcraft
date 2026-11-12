//! Gradient-filled WordArt: a run whose fill is a vertical yellow-to-red gradient, in a text body
//! warped by a preset (`a:prstTxWarp`), draws the gradient through the warp. PowerPoint draws every
//! warped glyph yellow at its top and red-orange at its bottom; a flat first-stop colour is wrong.

use deckcraft_color::Rgba;
use deckcraft_model::style::{Fill, Gradient, GradientShape, GradientStop, Line};
use deckcraft_model::text::{Paragraph, TextBody};
use deckcraft_model::{ColorRef, Presentation, Shape, ShapeId, Xfrm};
use deckcraft_render::{RenderOpts, render_slide};

const YELLOW: Rgba = Rgba::rgb(0xFF, 0xE7, 0x01);
const RED: Rgba = Rgba::rgb(0xFE, 0x3E, 0x02);

fn gradient() -> Fill {
    let stop = |pos, c| GradientStop { pos, color: ColorRef::rgb(c) };
    Fill::Gradient(Gradient {
        tile: [0.0; 4],
        stops: vec![stop(0.0, YELLOW), stop(1.0, RED)],
        shape: GradientShape::Linear { angle: 90.0, scaled: false },
        rotate_with_shape: true,
        flip: None,
    })
}

/// The green values of every warm inked pixel (red > 200, blue < 120) of "HHHH" at 60 pt filled
/// with `fill`, warped by `warp`.
fn warm_greens(fill: Fill, warp: Option<&str>) -> Vec<u8> {
    let mut p = Presentation::default();
    let mut para = Paragraph::new("HHHH");
    para.runs[0].props.size = Some(60.0);
    para.runs[0].props.font = Some("Liberation Sans".into());
    para.runs[0].props.fill = Some(fill);
    let mut body = TextBody { paragraphs: vec![para], ..Default::default() };
    body.body.warp = warp.map(String::from);
    let shape = Shape {
        id: ShapeId(2),
        xfrm: Some(Xfrm::new(40.0, 40.0, 500.0, 160.0)),
        fill: Some(Fill::None),
        line: Some(Line { fill: Some(Fill::None), ..Default::default() }),
        text: Some(body),
        ..Default::default()
    };
    std::sync::Arc::make_mut(&mut p.slides[0]).shapes = vec![shape];
    let img = render_slide(&p, 0, &RenderOpts { scale: 1.0, ..Default::default() });
    let mut out = Vec::new();
    for y in 0..img.height {
        for x in 0..img.width {
            let c = img.pixel(x, y);
            if c[3] > 200 && c[0] > 200 && c[2] < 120 {
                out.push(c[1]);
            }
        }
    }
    out
}

fn spread(greens: &[u8]) -> (usize, usize) {
    (greens.iter().filter(|g| **g > 190).count(), greens.iter().filter(|g| **g < 110).count())
}

#[test]
fn warped_gradient_text_draws_the_gradient() {
    let g = warm_greens(gradient(), Some("textArchUp"));
    let (yellow, red) = spread(&g);
    assert!(g.len() > 500, "too little ink: {}", g.len());
    assert!(yellow > 50 && red > 50, "warped gradient text: {yellow} near-yellow px, {red} near-red px of {}", g.len());
}

#[test]
fn unwarped_gradient_and_warped_solid_are_unchanged() {
    // Guards (pass today).
    let (yellow, red) = spread(&warm_greens(gradient(), None));
    assert!(yellow > 50 && red > 50, "unwarped gradient: {yellow} / {red}");
    let (yellow, red) = spread(&warm_greens(Fill::solid(ColorRef::rgb(YELLOW)), Some("textArchUp")));
    assert!(yellow > 50 && red == 0, "warped solid yellow: {yellow} / {red}");
}
