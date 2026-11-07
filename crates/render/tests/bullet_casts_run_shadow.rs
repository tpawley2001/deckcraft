//! A bullet casts the outer shadow of its paragraph's text, as PowerPoint draws it (measured from its
//! PDF of a real deck: a Wingdings bullet under runs with a 3 pt, 45 degree black outer shadow shows
//! black shadow ink down-right of the bullet's own ink).

use deckcraft_color::Rgba;
use deckcraft_model::style::{Fill, Line, Shadow};
use deckcraft_model::text::{Bullet, Paragraph, TextBody};
use deckcraft_model::{ColorRef, Presentation, Shape, ShapeId, Xfrm};
use deckcraft_render::{RenderOpts, render_slide};

const SCALE: f64 = 4.0; // px per pt
const BOX_X: f64 = 50.0;
const BOX_Y: f64 = 50.0;
const INSET: f64 = 7.2;

fn shadow() -> Shadow {
    Shadow {
        color: ColorRef::rgb(Rgba::rgb(0, 0, 0)),
        blur: 3.0,
        dist: 3.0,
        dir: 45.0,
        inner: false,
        sx: 1.0,
        sy: 1.0,
        kx: 0.0,
        ky: 0.0,
        align: "tl".into(),
        rotate_with_shape: true,
    }
}

/// Dark (shadow) pixels in the band 0.5..4 pt right of and below the bullet's red ink, and the
/// count of red bullet pixels.
fn bullet_shadow(font: Option<&str>, ch: &str, with_shadow: bool) -> (usize, usize) {
    let mut p = Presentation::default();
    let mut para = Paragraph::new("HHH");
    para.runs[0].props.size = Some(32.0);
    para.runs[0].props.fill = Some(Fill::solid(ColorRef::rgb(Rgba::rgb(0, 0, 255))));
    if with_shadow {
        para.runs[0].props.effects_own = Some(true);
        para.runs[0].props.shadow = Some(shadow());
    }
    para.props.bullet = Some(Bullet::Char { char: ch.into() });
    para.props.bullet_font = font.map(Into::into);
    para.props.bullet_size = Some(0.8);
    para.props.bullet_color = Some(ColorRef::rgb(Rgba::rgb(255, 0, 0)));
    para.props.margin_left = Some(36.0);
    para.props.indent = Some(-36.0);
    let mut body = TextBody { paragraphs: vec![para], ..Default::default() };
    body.body.inset_l = Some(INSET);
    body.body.inset_t = Some(INSET);
    let shape = Shape {
        id: ShapeId(2),
        xfrm: Some(Xfrm::new(BOX_X, BOX_Y, 400.0, 100.0)),
        fill: Some(Fill::None),
        line: Some(Line { fill: Some(Fill::None), ..Default::default() }),
        text: Some(body),
        ..Default::default()
    };
    std::sync::Arc::make_mut(&mut p.slides[0]).shapes = vec![shape];
    let img = render_slide(&p, 0, &RenderOpts { scale: SCALE, ..Default::default() });
    let px = |pt: f64| (pt * SCALE).round() as u32;
    let red = |x: u32, y: u32| {
        let c = img.pixel(x, y);
        c[3] > 0 && c[0] >= 160 && c[1] < 110 && c[2] < 110
    };
    // Shadow: grey/black, not red and not the blue text.
    let dark = |x: u32, y: u32| {
        let c = img.pixel(x, y);
        c[3] > 0 && c[0] < 200 && c[0].abs_diff(c[1]) < 40 && c[1].abs_diff(c[2]) < 40
    };
    // The bullet hangs between the inset edge and the text start, 36 pt in.
    let (x0, x1, y0, y1) = (px(BOX_X + INSET - 2.0), px(BOX_X + INSET + 32.0), px(BOX_Y), px(BOX_Y + 80.0));
    let mut bb = (u32::MAX, u32::MAX, 0, 0);
    let mut reds = 0;
    for y in y0..y1 {
        for x in x0..x1 {
            if red(x, y) {
                reds += 1;
                bb = (bb.0.min(x), bb.1.min(y), bb.2.max(x), bb.3.max(y));
            }
        }
    }
    assert!(reds > 0, "the bullet is drawn");
    // Below-right of the bullet, outside its ink: rows/columns 0.5..4 pt past its right and bottom edges.
    let (gap, reach) = (px(0.5), px(4.0));
    let mut darks = 0;
    for y in bb.1 + gap..=bb.3 + reach {
        for x in bb.0 + gap..=bb.2 + reach {
            let past_edge = x > bb.2 + gap || y > bb.3 + gap;
            if past_edge && !red(x, y) && dark(x, y) {
                darks += 1;
            }
        }
    }
    (darks, reds)
}

#[test]
fn glyph_bullet_casts_the_run_shadow() {
    let (with, _) = bullet_shadow(Some("Arial"), "\u{2022}", true);
    let (without, _) = bullet_shadow(Some("Arial"), "\u{2022}", false);
    assert!(with >= 20, "a shadow is drawn down-right of the bullet ({with} px)");
    assert!(without <= 2, "no run shadow, no bullet shadow ({without} px)");
}

#[test]
fn vector_bullet_casts_the_run_shadow() {
    // Wingdings 0xA8 is drawn as a vector square frame.
    let (with, _) = bullet_shadow(Some("Wingdings"), "\u{f0a8}", true);
    let (without, _) = bullet_shadow(Some("Wingdings"), "\u{f0a8}", false);
    assert!(with >= 20, "a shadow is drawn down-right of the square bullet ({with} px)");
    assert!(without <= 2, "no run shadow, no bullet shadow ({without} px)");
}

#[test]
fn the_text_itself_casts_its_shadow() {
    // Guard: the run's shadow is drawn under the text in this set-up, so the bullet can follow it.
    let mut p = Presentation::default();
    let mut para = Paragraph::new("HHH");
    para.runs[0].props.size = Some(32.0);
    para.runs[0].props.fill = Some(Fill::solid(ColorRef::rgb(Rgba::rgb(0, 0, 255))));
    para.runs[0].props.effects_own = Some(true);
    para.runs[0].props.shadow = Some(shadow());
    let mut body = TextBody { paragraphs: vec![para], ..Default::default() };
    body.body.inset_l = Some(INSET);
    body.body.inset_t = Some(INSET);
    let shape = Shape {
        id: ShapeId(2),
        xfrm: Some(Xfrm::new(BOX_X, BOX_Y, 400.0, 100.0)),
        fill: Some(Fill::None),
        line: Some(Line { fill: Some(Fill::None), ..Default::default() }),
        text: Some(body),
        ..Default::default()
    };
    std::sync::Arc::make_mut(&mut p.slides[0]).shapes = vec![shape];
    let img = render_slide(&p, 0, &RenderOpts { scale: SCALE, ..Default::default() });
    let dark = (0..img.height)
        .flat_map(|y| (0..img.width).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            let c = img.pixel(x, y);
            c[3] > 0 && c[0] < 200 && c[0].abs_diff(c[1]) < 40 && c[1].abs_diff(c[2]) < 40
        })
        .count();
    assert!(dark >= 50, "the text's shadow is drawn ({dark} px)");
}
