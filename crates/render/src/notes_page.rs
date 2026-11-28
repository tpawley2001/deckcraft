//! The notes page's own text (notes master header, date, footer, page number and a slide's extra
//! notes-page text) drawn by the slide text renderer, for the Notes Page view.

use deckcraft_model::Presentation;
use kurbo::Affine;
use vello_cpu::RenderContext;

use crate::renderer::{RENDERER, Renderer};
use crate::{Image, MAX_SIDE, place_master_texts, place_notes_page_texts};

/// The notes-page text of slide `slide` (page number `n`) drawn by the slide renderer's own text
/// path onto a transparent image of the notes page (`pres.notes_size`) at `scale` pixels per point.
///
/// Each run keeps its typeface, weight, style and colour, as on a printed notes page. Without a
/// notes master the image is transparent; a non-finite or non-positive `scale` gives 1 x 1.
pub fn render_notes_page_text(pres: &Presentation, slide: usize, n: usize, scale: f64) -> Image {
    if !scale.is_finite() || scale <= 0.0 {
        return Image { width: 1, height: 1, pixels: vec![0; 4] };
    }
    let side = |v: f64| {
        let v = (v * scale).round();
        if v.is_finite() { v.clamp(1.0, f64::from(MAX_SIDE)) as u16 } else { 1 }
    };
    let (w, h) = (side(pres.notes_size.width), side(pres.notes_size.height));
    let blank = || Image { width: u32::from(w), height: u32::from(h), pixels: vec![0; usize::from(w) * usize::from(h) * 4] };
    let Some(master) = pres.notes_master.as_deref() else { return blank() };
    let draw = || {
        let texts = match pres.slides.get(slide) {
            Some(s) => place_notes_page_texts(pres, master, s, n),
            None => place_master_texts(pres, master, n),
        };
        let mut ctx = RenderContext::new_with(w, h, vello_cpu::RenderSettings { num_threads: 0, ..Default::default() });
        for t in texts {
            // The placed transform already holds the text rotation and flip handling.
            let mut layout = t.layout;
            layout.rotation = 0.0;
            let tr = layout.inner;
            crate::draw_layout(&mut ctx, &layout, tr, Affine::scale(scale) * t.transform);
        }
        RENDERER.with(|r| r.borrow_mut().finish(ctx, w, h))
    };
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(draw)) {
        Ok(img) => img,
        Err(_) => {
            log::error!("rendering notes-page text panicked; showing no text");
            RENDERER.with(|r| *r.borrow_mut() = Renderer::default());
            blank()
        }
    }
}
