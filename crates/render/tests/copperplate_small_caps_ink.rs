//! A missing Copperplate Gothic Bold draws its lowercase letters as small capitals, as the font
//! itself does: "Sup" at 72 pt inks a 'u' about 0.80 times as tall as the 'S', and 'u' and 'p' have
//! flat capital tops at the same height (no ascender). Calibri keeps its ordinary lowercase.

use deckcraft_color::Rgba;
use deckcraft_fonts::FontDb;
use deckcraft_model::style::{Fill, Line};
use deckcraft_model::text::{Paragraph, TextBody};
use deckcraft_model::{ColorRef, Presentation, Shape, ShapeId, Xfrm};
use deckcraft_render::{RenderOpts, render_slide};

const SCALE: f64 = 2.0; // px per pt

/// Each letter's ink (top row, bottom row) for "Sup" in `font` at 72 pt: inked column runs left to
/// right, one per letter.
fn letters(font: &str) -> Vec<(usize, usize)> {
    let mut p = Presentation::default();
    let mut para = Paragraph::new("Sup");
    para.runs[0].props.size = Some(72.0);
    para.runs[0].props.font = Some(font.into());
    para.runs[0].props.fill = Some(Fill::solid(ColorRef::rgb(Rgba::rgb(0, 0, 0))));
    let body = TextBody { paragraphs: vec![para], ..Default::default() };
    let shape = Shape {
        id: ShapeId(2),
        xfrm: Some(Xfrm::new(40.0, 40.0, 500.0, 140.0)),
        fill: Some(Fill::None),
        line: Some(Line { fill: Some(Fill::None), ..Default::default() }),
        text: Some(body),
        ..Default::default()
    };
    std::sync::Arc::make_mut(&mut p.slides[0]).shapes = vec![shape];
    let img = render_slide(&p, 0, &RenderOpts { scale: SCALE, ..Default::default() });
    let dark = |x: u32, y: u32| {
        let c = img.pixel(x, y);
        c[3] > 0 && c[0] < 128 && c[1] < 128 && c[2] < 128
    };
    let inked: Vec<bool> = (0..img.width).map(|x| (0..img.height).any(|y| dark(x, y))).collect();
    let mut out = vec![];
    let mut x = 0;
    while x < inked.len() {
        if !inked[x] {
            x += 1;
            continue;
        }
        let x0 = x;
        while x < inked.len() && inked[x] {
            x += 1;
        }
        let rows: Vec<u32> = (0..img.height).filter(|&y| (x0..x).any(|cx| dark(cx as u32, y))).collect();
        out.push((*rows.first().expect("ink") as usize, *rows.last().expect("ink") as usize));
    }
    out
}

#[test]
fn missing_copperplate_draws_small_capitals() {
    if FontDb::global().has_family("Copperplate Gothic Bold") {
        return; // installed: drawn as itself
    }
    let l = letters("Copperplate Gothic Bold");
    assert_eq!(l.len(), 3, "three separate letters: {l:?}");
    let h = |i: usize| (l[i].1 - l[i].0 + 1) as f64;
    let r = h(1) / h(0);
    assert!((0.76..=0.84).contains(&r), "u/S ink height {r:.3}: {l:?}");
    // 'u' and 'p' are capitals: flat tops at one height, 'p' without a descender below 'u'.
    assert!(l[1].0.abs_diff(l[2].0) <= 1, "u and p tops differ: {l:?}");
    assert!(l[1].1.abs_diff(l[2].1) <= 1, "p is a capital P on the baseline: {l:?}");
    // Small capitals sit on the baseline with the capital.
    assert!(l[0].1.abs_diff(l[1].1) <= 3, "baseline: {l:?}");
}

#[test]
fn calibri_keeps_its_lowercase() {
    let l = letters("Calibri");
    assert_eq!(l.len(), 3, "{l:?}");
    let h = |i: usize| (l[i].1 - l[i].0 + 1) as f64;
    // An ordinary x-height 'u' (about half the capital), and a 'p' descending below it.
    assert!(h(1) / h(0) < 0.76, "u/S ink height {:.3}: {l:?}", h(1) / h(0));
    assert!(l[2].1 > l[1].1 + 10, "p descends: {l:?}");
}
