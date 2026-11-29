//! The Notes Page view draws the notes master's header, footer, date and page number (and a
//! slide's extra notes-page text) with the slide renderer's own text path, so each run keeps its
//! typeface, weight and colour, as PowerPoint's Notes Page view shows them.

use std::sync::Arc;

use deckcraft_model::text::{Run, RunProps, TextBody};
use deckcraft_model::{ColorRef, Fill, Master, PhType, Placeholder, Presentation, Rgba, Shape, Size, Xfrm};
use deckcraft_render::render_notes_page_text;

const FOOTER: (f64, f64, f64, f64) = (30.0, 600.0, 400.0, 80.0);

fn footer(text: &str, props: RunProps) -> Shape {
    let mut body = TextBody::from_text(text);
    if let Some(p) = body.paragraphs.first_mut() {
        p.runs = vec![Run::with(text, props)];
    }
    Shape {
        ph: Some(Placeholder { kind: PhType::Footer, ..Default::default() }),
        text: Some(body),
        xfrm: Some(Xfrm::new(FOOTER.0, FOOTER.1, FOOTER.2, FOOTER.3)),
        ..Default::default()
    }
}

fn deck(master: Option<Master>) -> Presentation {
    let mut p = deckcraft_model::defaults::new_presentation(None);
    p.notes_size = Size::new(540.0, 720.0);
    p.notes_master = master.map(Arc::new);
    p
}

fn deck_with_footer(text: &str, props: RunProps) -> Presentation {
    deck(Some(Master { shapes: vec![footer(text, props)], ..Default::default() }))
}

fn red() -> Option<Fill> {
    Some(Fill::solid(ColorRef::rgb(Rgba::rgb(255, 0, 0))))
}

/// (x, y, r, g, b, a) of every pixel with any ink.
fn ink(img: &deckcraft_render::Image) -> Vec<(u32, u32, u8, u8, u8, u8)> {
    let mut out = vec![];
    for y in 0..img.height {
        for x in 0..img.width {
            let i = ((y * img.width + x) * 4) as usize;
            let px = &img.pixels[i..i + 4];
            if px[3] > 0 {
                out.push((x, y, px[0], px[1], px[2], px[3]));
            }
        }
    }
    out
}

fn ink_width(img: &deckcraft_render::Image) -> u32 {
    let xs: Vec<u32> = ink(img).iter().filter(|p| p.5 > 64).map(|p| p.0).collect();
    xs.iter().max().unwrap_or(&0) - xs.iter().min().unwrap_or(&0)
}

#[test]
fn image_is_the_notes_page_at_the_scale() {
    let img = render_notes_page_text(&deck_with_footer("Footer", RunProps::default()), 0, 1, 0.5);
    assert_eq!((img.width, img.height), (270, 360));
    assert_eq!(img.pixels.len(), 270 * 360 * 4);
}

#[test]
fn no_notes_master_draws_nothing() {
    let img = render_notes_page_text(&deck(None), 0, 1, 1.0);
    assert_eq!((img.width, img.height), (540, 720));
    assert!(img.pixels.chunks(4).all(|px| px[3] == 0), "transparent without a notes master");
}

#[test]
fn footer_is_drawn_in_its_box_and_colour() {
    let props = RunProps { size: Some(40.0), fill: red(), ..Default::default() };
    let img = render_notes_page_text(&deck_with_footer("WWWW", props), 0, 1, 1.0);
    let px = ink(&img);
    assert!(px.len() > 200, "the footer text is drawn: {} inked pixels", px.len());
    let (x0, y0, x1, y1) = (FOOTER.0 - 2.0, FOOTER.1 - 2.0, FOOTER.0 + FOOTER.2 + 2.0, FOOTER.1 + FOOTER.3 + 2.0);
    for &(x, y, ..) in &px {
        let (x, y) = (f64::from(x), f64::from(y));
        assert!(x >= x0 && x <= x1 && y >= y0 && y <= y1, "ink at ({x}, {y}) outside the footer box");
    }
    let solid: Vec<_> = px.iter().filter(|p| p.5 == 255).collect();
    assert!(!solid.is_empty(), "40 pt text has fully covered pixels");
    assert!(solid.iter().all(|p| p.2 > 200 && p.3 < 40 && p.4 < 40), "solid ink is the run's red");
}

#[test]
fn bold_run_draws_in_a_bold_face() {
    let text = "Quarterly board pack";
    let regular = render_notes_page_text(&deck_with_footer(text, RunProps { size: Some(28.0), ..Default::default() }), 0, 1, 1.0);
    let bold = render_notes_page_text(&deck_with_footer(text, RunProps { size: Some(28.0), bold: Some(true), ..Default::default() }), 0, 1, 1.0);
    let (r, b) = (ink(&regular).iter().map(|p| u64::from(p.5)).sum::<u64>(), ink(&bold).iter().map(|p| u64::from(p.5)).sum::<u64>());
    assert!(r > 0 && b as f64 >= 1.15 * r as f64, "bold ink {b} vs regular {r}");
}

#[test]
fn run_typeface_is_used() {
    let face = |f: &str| RunProps { size: Some(28.0), font: Some(f.to_string()), ..Default::default() };
    let mono = ink_width(&render_notes_page_text(&deck_with_footer("iiiiiiii", face("Courier New")), 0, 1, 1.0));
    let sans = ink_width(&render_notes_page_text(&deck_with_footer("iiiiiiii", face("Arial")), 0, 1, 1.0));
    assert!(sans > 0 && mono >= 2 * sans, "Courier New's fixed advance: mono {mono} px vs Arial {sans} px");
}

#[test]
fn degenerate_scale_gives_a_tiny_transparent_image() {
    for s in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        let img = render_notes_page_text(&deck_with_footer("Footer", RunProps::default()), 0, 1, s);
        assert_eq!((img.width, img.height), (1, 1), "scale {s}");
    }
}
