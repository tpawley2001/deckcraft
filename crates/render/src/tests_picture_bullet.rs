//! Picture bullets (`a:buBlip`) are drawn on the slide (P02-386).
#![allow(clippy::unwrap_used)]

use super::{RenderOpts, render_slide};
use deckcraft_model::text::{Bullet, TextBody};
use deckcraft_model::{MediaId, Presentation, Shape, ShapeId, Xfrm};

fn png(w: u32, h: u32, rgb: [u8; 3]) -> Vec<u8> {
    let mut out = std::io::Cursor::new(vec![]);
    image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(w, h, image::Rgb(rgb))).write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}

fn deck(bytes: Option<Vec<u8>>) -> Presentation {
    let mut p = Presentation::default();
    let media = match bytes {
        Some(b) => p.add_media("bullet.png", "image/png", b).unwrap(),
        None => MediaId(999),
    };
    let mut t = TextBody::from_text("Bullet");
    (t.body.inset_l, t.body.inset_t, t.body.inset_r, t.body.inset_b) = (Some(0.0), Some(0.0), Some(0.0), Some(0.0));
    for para in &mut t.paragraphs {
        para.props.bullet = Some(Bullet::Picture { media });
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

/// Blue pixels in the bullet's column (left of the text, which starts 27 pt in).
fn blue_in_bullet_column(p: &Presentation) -> usize {
    let img = render_slide(p, 0, &RenderOpts { scale: 1.0, ..Default::default() });
    let mut n = 0;
    for y in 100..160 {
        for x in 98..124 {
            let [r, g, b, _] = img.pixel(x, y);
            if b > 200 && r < 60 && g < 60 {
                n += 1;
            }
        }
    }
    n
}

#[test]
fn picture_bullet_is_drawn() {
    // A 19.25 pt square at scale 1: well over 200 blue pixels.
    let n = blue_in_bullet_column(&deck(Some(png(20, 20, [0, 0, 255]))));
    assert!(n > 200, "{n} blue pixels");
}

#[test]
fn missing_or_undecodable_picture_draws_nothing() {
    assert_eq!(blue_in_bullet_column(&deck(None)), 0);
    assert_eq!(blue_in_bullet_column(&deck(Some(vec![0x89, b'P', b'N', b'G', 0, 1]))), 0);
}
