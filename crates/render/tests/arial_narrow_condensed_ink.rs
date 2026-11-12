//! A missing "Arial Narrow" draws Arial's glyphs (Liberation Sans) condensed to 82%: "HHHH" at
//! 40 pt inks about 0.82 times as wide as the same text in Arial, and so does each "H" itself (the
//! measured advances alone already narrowed the run; the glyph shape is what changes).

use deckcraft_color::Rgba;
use deckcraft_fonts::FontDb;
use deckcraft_model::style::{Fill, Line};
use deckcraft_model::text::{Paragraph, TextBody};
use deckcraft_model::{ColorRef, Presentation, Shape, ShapeId, Xfrm};
use deckcraft_render::{RenderOpts, render_slide};

const SCALE: f64 = 4.0; // px per pt

/// The horizontal extent, in px, of the dark ink of "HHHH" in `font` at 40 pt, and of its first
/// "H" (the first run of inked columns: the crossbar joins the stems).
fn ink_width(font: &str) -> (f64, f64) {
    let mut p = Presentation::default();
    let mut para = Paragraph::new("HHHH");
    para.runs[0].props.size = Some(40.0);
    para.runs[0].props.font = Some(font.into());
    para.runs[0].props.fill = Some(Fill::solid(ColorRef::rgb(Rgba::rgb(0, 0, 0))));
    let body = TextBody { paragraphs: vec![para], ..Default::default() };
    let shape = Shape {
        id: ShapeId(2),
        xfrm: Some(Xfrm::new(40.0, 40.0, 500.0, 100.0)),
        fill: Some(Fill::None),
        line: Some(Line { fill: Some(Fill::None), ..Default::default() }),
        text: Some(body),
        ..Default::default()
    };
    std::sync::Arc::make_mut(&mut p.slides[0]).shapes = vec![shape];
    let img = render_slide(&p, 0, &RenderOpts { scale: SCALE, ..Default::default() });
    let inked: Vec<bool> = (0..img.width)
        .map(|x| {
            (0..img.height).any(|y| {
                let c = img.pixel(x, y);
                c[3] > 0 && c[0] < 128 && c[1] < 128 && c[2] < 128
            })
        })
        .collect();
    let x0 = inked.iter().position(|&i| i).expect("ink");
    let x1 = inked.iter().rposition(|&i| i).expect("ink");
    let first = inked[x0..].iter().position(|&i| !i).unwrap_or(x1 + 1 - x0);
    ((x1 - x0 + 1) as f64, first as f64)
}

#[test]
fn arial_narrow_inks_082_of_arial() {
    if FontDb::global().has_family("Arial Narrow") {
        return; // installed: drawn in itself
    }
    let (narrow, narrow_h) = ink_width("Arial Narrow");
    let (arial, arial_h) = ink_width("Arial");
    let r = narrow / arial;
    assert!((r - 0.82).abs() <= 0.82 * 0.03, "Arial Narrow ink {narrow} px vs Arial {arial} px: ratio {r:.3}");
    let r = narrow_h / arial_h;
    assert!((r - 0.82).abs() <= 0.82 * 0.03, "Arial Narrow H {narrow_h} px vs Arial H {arial_h} px: ratio {r:.3}");
}
