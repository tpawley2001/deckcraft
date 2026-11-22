//! An embedded object's preview (`ShapeKind::Opaque`) draws with the `a:srcRect` crop of its
//! frame's `p:pic/p:blipFill` (ECMA-376 Part 1 §20.1.8.55), as a picture's crop is drawn and as
//! PowerPoint draws it.
#![allow(clippy::unwrap_used)]

use super::{RenderOpts, render_slide};
use deckcraft_model::{Presentation, Shape, ShapeId, ShapeKind, Xfrm};

/// A 400 x 200 picture (drawn at about its own size, so sampling barely blurs the halves): left half red, right half blue.
fn two_colour_png() -> Vec<u8> {
    let img = image::RgbImage::from_fn(400, 200, |x, _| if x < 200 { image::Rgb([255, 0, 0]) } else { image::Rgb([0, 0, 255]) });
    let mut out = std::io::Cursor::new(vec![]);
    image::DynamicImage::ImageRgb8(img).write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}

fn frame(prefix: &str, src_rect: &str) -> String {
    let (p, a) = (prefix, prefix.replace('p', "a"));
    format!(
        "<{p}graphicFrame><a:graphic><a:graphicData><{p}oleObj r:id=\"rIdOle\"><{p}embed/><{p}pic>\
         <{p}blipFill><{a}blip r:embed=\"rIdPreview\"/>{src_rect}<{a}stretch><{a}fillRect/></{a}stretch></{p}blipFill>\
         </{p}pic></{p}oleObj></a:graphicData></a:graphic></{p}graphicFrame>"
    )
}

/// A 400 x 200 pt object at (100, 100) whose frame XML is `xml`.
fn render(xml: String) -> crate::raster::Image {
    let mut p = Presentation::default();
    let media = p.add_media("preview.png", "image/png", two_colour_png()).unwrap();
    let kind = ShapeKind::Opaque { xml, preview: Some(media), label: "Word.Document.8".into(), parts: vec![], external: vec![] };
    let sh = Shape { id: ShapeId(700), xfrm: Some(Xfrm::new(100.0, 100.0, 400.0, 200.0)), kind, ..Default::default() };
    std::sync::Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    render_slide(&p, 0, &RenderOpts { scale: 1.0, ..Default::default() })
}

fn red(px: [u8; 4]) -> bool {
    px[0] > 200 && px[2] < 60
}

fn blue(px: [u8; 4]) -> bool {
    px[2] > 200 && px[0] < 60
}

/// `r="50000"` keeps the left (red) half, stretched over the whole frame.
#[test]
fn a_cropped_object_preview_draws_its_crop() {
    let img = render(frame("p:", "<a:srcRect r=\"50000\"/>"));
    for (x, y) in [(105, 200), (300, 200), (497, 200)] {
        let px = img.pixel(x, y);
        assert!(red(px), "red at ({x}, {y}), got {px:?}");
    }
}

/// The kept XML may use other prefixes, or none.
#[test]
fn the_crop_is_read_whatever_the_prefix() {
    let img = render(frame("", "<srcRect r=\"50000\"/>"));
    let px = img.pixel(497, 200);
    assert!(red(px), "red at the right edge, got {px:?}");
}

/// Guard: without a crop the whole preview is drawn (blue on the right).
#[test]
fn an_uncropped_object_preview_draws_whole() {
    let img = render(frame("p:", ""));
    assert!(red(img.pixel(105, 200)), "{:?}", img.pixel(105, 200));
    assert!(blue(img.pixel(497, 200)), "{:?}", img.pixel(497, 200));
}

fn white(px: [u8; 4]) -> bool {
    px[0] > 240 && px[1] > 240 && px[2] > 240
}

/// A positive crop scales the whole preview up so the kept part fills the frame; the cut-away
/// parts stay hidden: nothing is drawn outside the 400 x 200 pt frame at (100, 100).
#[test]
fn a_cropped_object_preview_stays_inside_its_frame() {
    let cases: [(&str, [(u32, u32, bool); 2]); 3] = [
        ("<a:srcRect r=\"50000\"/>", [(600, 200, true), (497, 200, false)]),
        ("<a:srcRect l=\"25000\" r=\"25000\"/>", [(60, 200, true), (550, 200, true)]),
        ("<a:srcRect t=\"50000\"/>", [(150, 90, true), (150, 200, false)]),
    ];
    for (crop, probes) in cases {
        let img = render(frame("p:", crop));
        for (x, y, outside) in probes {
            let px = img.pixel(x, y);
            if outside {
                assert!(white(px), "{crop}: ({x}, {y}) is outside the frame and stays white, got {px:?}");
            } else {
                assert!(red(px), "{crop}: ({x}, {y}) is inside the frame and red, got {px:?}");
            }
        }
    }
}
