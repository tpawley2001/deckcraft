//! A Wingdings 0x77 bullet (a small black diamond) is drawn as one filled diamond 0.406 em across,
//! its left corner 0.084 em right of the bullet origin, as PowerPoint draws it (P02-485).
#![allow(clippy::unwrap_used)]

use super::{RenderOpts, render_slide};
use deckcraft_model::text::{Bullet, TextBody};
use deckcraft_model::{ColorRef, Presentation, Rgba, Shape, ShapeId, Xfrm};

const SCALE: f64 = 4.0;

fn deck() -> Presentation {
    let mut p = Presentation::default();
    let mut t = TextBody::from_text("Bullet");
    (t.body.inset_l, t.body.inset_t, t.body.inset_r, t.body.inset_b) = (Some(0.0), Some(0.0), Some(0.0), Some(0.0));
    for para in &mut t.paragraphs {
        para.props.bullet = Some(Bullet::Char { char: "w".into() });
        para.props.bullet_font = Some("Wingdings".into());
        para.props.bullet_color = Some(ColorRef::rgb(Rgba::rgb(0, 0, 255)));
        para.props.margin_left = Some(27.0);
        para.props.indent = Some(-27.0);
        for r in &mut para.runs {
            r.props.size = Some(28.0);
        }
    }
    let sh = Shape { id: ShapeId(20), xfrm: Some(Xfrm::new(100.0, 100.0, 300.0, 100.0)), text: Some(t), ..Default::default() };
    std::sync::Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    p
}

#[test]
fn wingdings_77_bullet_is_one_small_filled_diamond() {
    let img = render_slide(&deck(), 0, &RenderOpts { scale: SCALE, ..Default::default() });
    let blue = |x: u32, y: u32| {
        let [r, g, b, _] = img.pixel(x, y);
        b > 200 && r < 60 && g < 60
    };
    // The bullet column: left of the text, which starts 27 pt in.
    let (cols, rows) = ((100.0 * SCALE) as u32..(127.0 * SCALE) as u32, (100.0 * SCALE) as u32..(160.0 * SCALE) as u32);
    let (mut x0, mut y0, mut x1, mut y1, mut n) = (u32::MAX, u32::MAX, 0, 0, 0usize);
    for y in rows {
        for x in cols.clone() {
            if blue(x, y) {
                (x0, y0, x1, y1, n) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y), n + 1);
            }
        }
    }
    assert!(n > 0, "no bullet drawn");
    let (w, h) = (f64::from(x1 - x0 + 1), f64::from(y1 - y0 + 1));
    let want = 0.406 * 28.0 * SCALE;
    assert!((w - want).abs() < 3.0 && (h - want).abs() < 3.0, "diamond {w} x {h} px, want {want}");
    let left = (100.0 + 0.084 * 28.0) * SCALE;
    assert!((f64::from(x0) - left).abs() < 3.0, "left edge {x0} px, want {left}");
    // A rhombus fills half its box: centre filled, the box's corners empty.
    let fill = n as f64 / (w * h);
    assert!((fill - 0.5).abs() < 0.08, "fills {fill} of its box");
    assert!(blue((x0 + x1) / 2, (y0 + y1) / 2), "centre empty");
    for (x, y) in [(x0, y0), (x1, y0), (x0, y1), (x1, y1)] {
        assert!(!blue(x, y), "corner {x},{y} filled");
    }
}
