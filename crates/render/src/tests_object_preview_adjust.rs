//! An embedded object's preview (`ShapeKind::Opaque`) draws with the colour effects of its frame's
//! `p:pic/p:blipFill/a:blip` (ECMA-376 Part 1 §20.1.8.16 clrChange, §20.1.8.33 grayscl,
//! §20.1.8.11 biLevel, §20.1.8.40 lum), as a picture's are drawn and as PowerPoint draws them.
#![allow(clippy::unwrap_used)]

use super::{RenderOpts, render_slide};
use crate::renderer::preview_adjust;
use deckcraft_model::{ColorRef, Fill, Presentation, Rgba, Shape, ShapeId, ShapeKind, Xfrm};

/// A 2 x 2 picture: white on the left, black on the right.
fn white_black_png() -> Vec<u8> {
    let img = image::RgbImage::from_fn(2, 2, |x, _| if x == 0 { image::Rgb([255, 255, 255]) } else { image::Rgb([0, 0, 0]) });
    let mut out = std::io::Cursor::new(vec![]);
    image::DynamicImage::ImageRgb8(img).write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}

const CLEAR_FEFEFE: &str = "<a:clrChange><a:clrFrom><a:srgbClr val=\"FEFEFE\"/></a:clrFrom>\
     <a:clrTo><a:srgbClr val=\"FEFEFE\"><a:alpha val=\"0\"/></a:srgbClr></a:clrTo></a:clrChange>";

fn frame(prefix: &str, effects: &str) -> String {
    let (p, a) = (prefix, prefix.replace('p', "a"));
    let blip = if effects.is_empty() {
        format!("<{a}blip r:embed=\"rIdPreview\"/>")
    } else {
        format!("<{a}blip r:embed=\"rIdPreview\">{effects}</{a}blip>")
    };
    format!(
        "<{p}graphicFrame><a:graphic><a:graphicData><{p}oleObj r:id=\"rIdOle\"><{p}embed/><{p}pic>\
         <{p}blipFill>{blip}<{a}stretch><{a}fillRect/></{a}stretch></{p}blipFill>\
         </{p}pic></{p}oleObj></a:graphicData></a:graphic></{p}graphicFrame>"
    )
}

/// A 400 x 200 pt object at (100, 100) on a red slide, its frame XML `xml`.
fn render(xml: String) -> crate::raster::Image {
    let mut p = Presentation::default();
    let media = p.add_media("preview.png", "image/png", white_black_png()).unwrap();
    let kind = ShapeKind::Opaque { xml, preview: Some(media), label: "Image".into(), parts: vec![], external: vec![] };
    let sh = Shape { id: ShapeId(700), xfrm: Some(Xfrm::new(100.0, 100.0, 400.0, 200.0)), kind, ..Default::default() };
    let slide = std::sync::Arc::make_mut(&mut p.slides[0]);
    slide.background = Some(deckcraft_model::Background::fill(Fill::solid(ColorRef::rgb(Rgba::rgb(255, 0, 0)))));
    slide.shapes = vec![sh];
    render_slide(&p, 0, &RenderOpts { scale: 1.0, ..Default::default() })
}

/// The white half keyed out shows the red slide; the black half stays black.
#[test]
fn a_transparent_colour_shows_the_slide_through_the_preview() {
    let img = render(frame("p:", CLEAR_FEFEFE));
    let px = img.pixel(150, 200);
    assert!(px[0] > 200 && px[1] < 60 && px[2] < 60, "red through the white half, got {px:?}");
    let px = img.pixel(450, 200);
    assert!(px[0] < 60 && px[1] < 60 && px[2] < 60, "black half stays black, got {px:?}");
}

/// Guard: without a colour change the white half stays white.
#[test]
fn without_a_colour_change_white_stays_white() {
    let img = render(frame("p:", ""));
    let px = img.pixel(150, 200);
    assert!(px[0] > 200 && px[1] > 200 && px[2] > 200, "white, got {px:?}");
}

#[test]
fn the_adjust_is_read_whatever_the_prefix() {
    for prefix in ["p:", "pp:", ""] {
        let a_prefix = prefix.replace('p', "a");
        let effects = CLEAR_FEFEFE.replace("a:", &a_prefix);
        let adj = preview_adjust(&frame(prefix, &effects));
        assert_eq!(adj.clear_color, Some(Rgba::rgb(0xFE, 0xFE, 0xFE)), "prefix {prefix:?}");
    }
}

/// A colour change to another opaque colour is not a transparent colour.
#[test]
fn a_change_to_an_opaque_colour_is_not_a_transparent_colour() {
    let xml =
        frame("p:", "<a:clrChange><a:clrFrom><a:srgbClr val=\"FEFEFE\"/></a:clrFrom><a:clrTo><a:srgbClr val=\"00FF00\"/></a:clrTo></a:clrChange>");
    assert_eq!(preview_adjust(&xml).clear_color, None);
}

#[test]
fn colour_modes_and_luminance_are_read() {
    let adj = preview_adjust(&frame("p:", "<a:biLevel thresh=\"25000\"/><a:grayscl/><a:lum bright=\"50000\" contrast=\"-20000\"/>"));
    assert_eq!(adj.bilevel, Some(0.25));
    assert!(adj.grayscale);
    assert_eq!(adj.brightness, 0.5);
    assert_eq!(adj.contrast, -0.2);
    // A bare blip has none.
    assert_eq!(preview_adjust(&frame("p:", "")), Default::default());
}
