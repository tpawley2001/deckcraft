//! Text filled with a picture (`a:rPr/a:blipFill`, ECMA-376 Part 1 §20.1.8.14; Text Fill > Picture
//! or texture fill) draws the picture inside the glyphs, laid out over the line's text like a
//! gradient text fill, instead of the plain text colour.
#![allow(clippy::unwrap_used)]

use super::{Image, RENDERER, RenderOpts};
use deckcraft_model::style::{Fill, PictureFill, PictureMode};
use deckcraft_model::text::TextBody;
use deckcraft_model::{Presentation, Shape, ShapeId, Xfrm};

/// A 2 × 1 px PNG: left pixel red, right pixel blue.
fn red_blue_png() -> Vec<u8> {
    let mut img = image::RgbImage::new(2, 1);
    img.put_pixel(0, 0, image::Rgb([255, 0, 0]));
    img.put_pixel(1, 0, image::Rgb([0, 0, 255]));
    let mut png = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgb8(img).write_to(&mut png, image::ImageFormat::Png).unwrap();
    png.into_inner()
}

/// A text box at (100, 100) pt, one unwrapped line "HHHH" 60 pt filled with the red/blue picture
/// in `mode`, zero insets, the box just wider than the text.
fn deck(mode: PictureMode) -> Presentation {
    let mut p = Presentation::default();
    let media = p.add_media("image1.png", "image/png", red_blue_png()).unwrap();
    let mut t = TextBody::from_text("HHHH");
    for para in &mut t.paragraphs {
        for r in &mut para.runs {
            r.props.size = Some(60.0);
            r.props.fill = Some(Fill::Picture(PictureFill { media, mode: mode.clone(), ..Default::default() }));
        }
    }
    t.body.wrap = Some(false);
    t.body.inset_l = Some(0.0);
    t.body.inset_t = Some(0.0);
    t.body.inset_r = Some(0.0);
    t.body.inset_b = Some(0.0);
    let s = Shape { id: ShapeId(903), xfrm: Some(Xfrm::new(100.0, 100.0, 200.0, 90.0)), text_box: true, text: Some(t), ..Default::default() };
    std::sync::Arc::make_mut(&mut p.slides[0]).shapes = vec![s];
    p
}

fn render(p: &Presentation) -> Image {
    RENDERER.with(|r| r.borrow_mut().slide(p, &p.slides[0], 0, &RenderOpts { scale: 1.0, ..Default::default() }))
}

fn red(c: [u8; 4]) -> bool {
    c[0] > 180 && c[1] < 80 && c[2] < 80
}
fn blue(c: [u8; 4]) -> bool {
    c[2] > 180 && c[0] < 80 && c[1] < 80
}

/// Columns (x, from 90 to 330) holding a pixel passing `hit` in rows 100..190.
fn cols(img: &Image, hit: impl Fn([u8; 4]) -> bool) -> Vec<u32> {
    (90..330u32).filter(|&x| (100..190u32).any(|y| hit(img.pixel(x, y)))).collect()
}

#[test]
fn stretched_picture_fills_the_letters() {
    let img = render(&deck(PictureMode::Stretch { fill_rect: [0.0; 4] }));
    let (r, b) = (cols(&img, red), cols(&img, blue));
    assert!(!r.is_empty(), "the left of the text shows the picture's red half");
    assert!(!b.is_empty(), "the right of the text shows the picture's blue half");
    let (r_mid, b_mid) = (r.iter().sum::<u32>() / r.len() as u32, b.iter().sum::<u32>() / b.len() as u32);
    assert!(r_mid < b_mid, "red on the left ({r_mid}), blue on the right ({b_mid})");
    // Only the glyphs are filled: the gap between the first H's stems stays white.
    let dark_or_coloured = (100..190u32)
        .filter(|&y| {
            let c = img.pixel(*r.first().unwrap() + 20, y);
            red(c) || blue(c)
        })
        .count();
    assert!(dark_or_coloured < 60, "not a filled rectangle ({dark_or_coloured} coloured rows in the H's counter column)");
}

#[test]
fn tiled_picture_fills_the_letters() {
    let img = render(&deck(PictureMode::Tile { tx: 0.0, ty: 0.0, sx: 20.0, sy: 20.0, flip: "none".into(), align: "tl".into() }));
    assert!(
        !cols(&img, red).is_empty() && !cols(&img, blue).is_empty(),
        "tiles of the 2 px picture at 2000% (about 15 pt per picture pixel) show both colours"
    );
}
