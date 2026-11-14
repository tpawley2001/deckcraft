//! A Wingdings 0xD8 bullet (without Wingdings) draws PowerPoint's 3-D arrowhead: the lower half
//! filled, the upper half only outlined along its two outer edges.
#![allow(clippy::unwrap_used)]

use super::{Ctx, Rect, RenderOpts, render_slide};
use deckcraft_model::text::{Bullet, TextBody};
use deckcraft_model::{Presentation, Shape, ShapeId, Xfrm};
use deckcraft_text::{DecoLine, NoFields, Opts};

const SCALE: f64 = 4.0;

fn deck() -> (Presentation, Shape) {
    let mut p = Presentation::default();
    let mut t = TextBody::from_text("Bullet");
    (t.body.inset_l, t.body.inset_t, t.body.inset_r, t.body.inset_b) = (Some(0.0), Some(0.0), Some(0.0), Some(0.0));
    for para in &mut t.paragraphs {
        para.props.bullet = Some(Bullet::Char { char: "\u{d8}".into() });
        para.props.bullet_font = Some("Wingdings".into());
        para.props.margin_left = Some(40.0);
        para.props.indent = Some(-40.0);
        for r in &mut para.runs {
            r.props.size = Some(40.0);
        }
    }
    let sh = Shape { id: ShapeId(20), xfrm: Some(Xfrm::new(100.0, 100.0, 400.0, 100.0)), text: Some(t), ..Default::default() };
    std::sync::Arc::make_mut(&mut p.slides[0]).shapes = vec![sh.clone()];
    (p, sh)
}

#[test]
fn arrowhead_bullet_lower_half_filled_upper_half_hollow() {
    let (p, sh) = deck();
    let ctx = Ctx::for_slide(&p, &p.slides[0]).unwrap();
    let l = deckcraft_text::layout(
        &ctx,
        &sh,
        sh.text.as_ref().unwrap(),
        &Opts { rect: Rect::new(100.0, 100.0, 500.0, 200.0), fields: &NoFields, prompt_color: None, no_shrink: false },
    );
    let d = l.decos.iter().find(|d| matches!(d.line, DecoLine::ArrowHead3d { .. })).expect("arrowhead bullet");
    let r = d.rect;
    let img = render_slide(&p, 0, &RenderOpts { scale: SCALE, ..Default::default() });
    let px = |x: f64, y: f64| img.pixel((x * SCALE).round() as u32, (y * SCALE).round() as u32);
    let ink = |c: [u8; 4]| c[0] < 80 && c[1] < 80 && c[2] < 80;
    let (w, h) = (r.width(), r.height());
    // Inside the lower half (between the notch and the tip, a quarter of the height below the middle).
    let (lx, ly) = (r.x0 + 0.35 * w, r.y0 + 0.65 * h);
    assert!(ink(px(lx, ly)), "lower half {:?} in {r:?}", px(lx, ly));
    // The same point mirrored into the upper half is hollow.
    let uy = r.y0 + 0.35 * h;
    assert!(!ink(px(lx, uy)), "upper half {:?} in {r:?}", px(lx, uy));
    // The upper half's outer edge (top corner to tip) is stroked: just inside it, halfway along.
    let (ex, ey) = (r.x0 + 0.5 * w, r.y0 + 0.25 * h + 0.4);
    assert!(ink(px(ex, ey)), "top edge {:?} in {r:?}", px(ex, ey));
    // Just outside that edge is empty.
    assert!(!ink(px(ex, ey - 1.5)), "above the top edge {:?} in {r:?}", px(ex, ey - 1.5));
}
