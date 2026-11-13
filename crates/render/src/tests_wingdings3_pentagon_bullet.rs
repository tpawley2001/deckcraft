//! A Wingdings 3 0xB4 bullet is filled as a pentagon arrow: a rectangle whose right end is a point.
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
        para.props.bullet = Some(Bullet::Char { char: "\u{b4}".into() });
        para.props.bullet_font = Some("Wingdings 3".into());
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
fn pentagon_bullet_fills_its_body_but_not_beside_its_point() {
    let (p, sh) = deck();
    let ctx = Ctx::for_slide(&p, &p.slides[0]).unwrap();
    let l = deckcraft_text::layout(
        &ctx,
        &sh,
        sh.text.as_ref().unwrap(),
        &Opts { rect: Rect::new(100.0, 100.0, 500.0, 200.0), fields: &NoFields, prompt_color: None, no_shrink: false },
    );
    let d = l.decos.iter().find(|d| matches!(d.line, DecoLine::Pentagon { .. })).expect("pentagon bullet");
    let body = if let DecoLine::Pentagon { body } = d.line { body } else { 0.0 };
    let r = d.rect;
    let img = render_slide(&p, 0, &RenderOpts { scale: SCALE, ..Default::default() });
    let px = |x: f64, y: f64| img.pixel((x * SCALE).round() as u32, (y * SCALE).round() as u32);
    let ink = |c: [u8; 4]| c[0] < 80 && c[1] < 80 && c[2] < 80;
    let mid = (r.y0 + r.y1) / 2.0;
    // The rectangle part's centre is the bullet colour (the text's, black).
    assert!(ink(px(r.x0 + body / 2.0, mid)), "body centre {:?} in {r:?}", px(r.x0 + body / 2.0, mid));
    // The apex reaches the right end on the middle line.
    assert!(ink(px(r.x1 - 1.0, mid)), "near the apex {:?}", px(r.x1 - 1.0, mid));
    // Right of where the point starts, near the top edge, is outside the arrow (a rectangle would fill it).
    let (gx, gy) = (r.x0 + body + (r.width() - body) * 0.8, r.y0 + 1.0);
    assert!(!ink(px(gx, gy)), "beside the point {:?}", px(gx, gy));
    // Just above the rectangle's top-right corner is empty.
    assert!(!ink(px(r.x0 + body, r.y0 - 1.0)), "above the corner {:?}", px(r.x0 + body, r.y0 - 1.0));
}
