//! A shape with no fill and no outline casts its outer shadow from its text, as PowerPoint draws it.
//! Measured from Microsoft 365 PowerPoint's PDF of a real deck: an unfilled, unoutlined title with a
//! black outer shadow (blur 0, 35921 EMU = 2.83 pt at 45 degrees) shows an opaque black copy of the
//! text about 2 pt right and 2 pt down under the coloured glyphs, even though the runs carry an
//! empty effect list of their own. A filled shape's shadow stays the box's shadow.

use deckcraft_color::Rgba;
use deckcraft_model::style::{Effects, Fill, Line, Shadow};
use deckcraft_model::text::{Paragraph, TextBody};
use deckcraft_model::{ColorRef, Presentation, Shape, ShapeId, Xfrm};
use deckcraft_render::{RenderOpts, render_slide};

const SCALE: f64 = 4.0; // px per pt
const BOX: (f64, f64, f64, f64) = (50.0, 50.0, 400.0, 100.0);
const INSET: f64 = 7.2;
/// 35921 EMU in points.
const DIST: f64 = 35921.0 / 12700.0;

fn shadow() -> Shadow {
    Shadow {
        color: ColorRef::rgb(Rgba::rgb(0, 0, 0)),
        blur: 0.0,
        dist: DIST,
        dir: 45.0,
        inner: false,
        sx: 1.0,
        sy: 1.0,
        kx: 0.0,
        ky: 0.0,
        align: "b".into(),
        rotate_with_shape: false,
    }
}

struct Case {
    shape_fill: Fill,
    shape_shadow: bool,
    empty_run_effects: bool,
}

/// (dark shadow pixels inside the box, orange text pixels, best (dx, dy) in px that moves the
/// orange ink onto the dark ink).
fn render(c: &Case) -> (usize, usize, (i32, i32)) {
    let mut p = Presentation::default();
    let mut para = Paragraph::new("HEH");
    para.runs[0].props.size = Some(36.0);
    para.runs[0].props.bold = Some(true);
    para.runs[0].props.fill = Some(Fill::solid(ColorRef::rgb(Rgba::rgb(255, 102, 0))));
    if c.empty_run_effects {
        // `<a:effectLst/>` on the run: its own effects, none of them a shadow.
        para.runs[0].props.effects_own = Some(true);
    }
    let mut body = TextBody { paragraphs: vec![para], ..Default::default() };
    body.body.inset_l = Some(INSET);
    body.body.inset_t = Some(INSET);
    let shape = Shape {
        id: ShapeId(2),
        xfrm: Some(Xfrm::new(BOX.0, BOX.1, BOX.2, BOX.3)),
        fill: Some(c.shape_fill.clone()),
        line: Some(Line { fill: Some(Fill::None), ..Default::default() }),
        effects: c.shape_shadow.then(|| Effects { outer_shadow: Some(shadow()), ..Default::default() }),
        text: Some(body),
        ..Default::default()
    };
    std::sync::Arc::make_mut(&mut p.slides[0]).shapes = vec![shape];
    let img = render_slide(&p, 0, &RenderOpts { scale: SCALE, ..Default::default() });
    let px = |pt: f64| (pt * SCALE).round() as u32;
    // Inside the box only, so a filled box's own shadow (outside its edges) never counts.
    let (x0, y0, x1, y1) = (px(BOX.0 + 1.0), px(BOX.1 + 1.0), px(BOX.0 + BOX.2 - 1.0), px(BOX.1 + BOX.3 - 1.0));
    let orange = |x: u32, y: u32| {
        let c = img.pixel(x, y);
        c[3] > 0 && c[0] >= 200 && (60..=150).contains(&c[1]) && c[2] < 80
    };
    let dark = |x: u32, y: u32| {
        let c = img.pixel(x, y);
        c[3] > 0 && c[0] < 80 && c[1] < 80 && c[2] < 80
    };
    let (mut darks, mut oranges) = (Vec::new(), Vec::new());
    for y in y0..y1 {
        for x in x0..x1 {
            if dark(x, y) {
                darks.push((x as i32, y as i32));
            }
            if orange(x, y) {
                oranges.push((x as i32, y as i32));
            }
        }
    }
    let set: std::collections::HashSet<(i32, i32)> = darks.iter().copied().collect();
    let mut best = (0usize, (0, 0));
    for dy in 0..=16 {
        for dx in 0..=16 {
            let hits = oranges.iter().filter(|&&(x, y)| set.contains(&(x + dx, y + dy))).count();
            if hits > best.0 {
                best = (hits, (dx, dy));
            }
        }
    }
    (darks.len(), oranges.len(), best.1)
}

/// The shadow's offset in px at SCALE: dist * cos 45 = 2.0 pt = 8 px each way.
fn expected_offset() -> f64 {
    DIST * std::f64::consts::FRAC_1_SQRT_2 * SCALE
}

#[test]
fn unfilled_shape_casts_its_shadow_from_the_text() {
    let (dark, orange, (dx, dy)) = render(&Case { shape_fill: Fill::None, shape_shadow: true, empty_run_effects: false });
    assert!(orange > 500, "the text is drawn ({orange} px)");
    assert!(dark >= 300, "the shape's shadow is drawn under the text ({dark} px)");
    let e = expected_offset();
    assert!((f64::from(dx) - e).abs() <= 1.5 && (f64::from(dy) - e).abs() <= 1.5, "shadow offset ({dx}, {dy}) px, expected about {e:.1} each way");
}

#[test]
fn empty_run_effect_list_still_takes_the_shape_shadow() {
    let (dark, _, (dx, dy)) = render(&Case { shape_fill: Fill::None, shape_shadow: true, empty_run_effects: true });
    assert!(dark >= 300, "an empty run effect list does not turn the shape's text shadow off ({dark} px)");
    let e = expected_offset();
    assert!((f64::from(dx) - e).abs() <= 1.5 && (f64::from(dy) - e).abs() <= 1.5, "shadow offset ({dx}, {dy}) px, expected about {e:.1} each way");
}

#[test]
fn filled_shape_text_casts_no_shadow() {
    // Guard: with a fill, the shadow belongs to the box (outside it); the text casts none.
    let fill = Fill::solid(ColorRef::rgb(Rgba::rgb(255, 255, 204)));
    let (dark, orange, _) = render(&Case { shape_fill: fill, shape_shadow: true, empty_run_effects: false });
    assert!(orange > 500, "the text is drawn ({orange} px)");
    assert!(dark <= 5, "no text shadow inside a filled box ({dark} px)");
}

#[test]
fn no_shape_shadow_no_text_shadow() {
    // Guard: an unfilled shape without a shadow draws plain text.
    let (dark, orange, _) = render(&Case { shape_fill: Fill::None, shape_shadow: false, empty_run_effects: false });
    assert!(orange > 500, "the text is drawn ({orange} px)");
    assert!(dark <= 5, "no shadow ({dark} px)");
}
