//! The notes page's own text (notes master header, date, footer, page number and a slide's extra
//! notes-page text) drawn by the slide text renderer, for the Notes Page view.

use deckcraft_model::Presentation;

use crate::Image;

/// The notes-page text of slide `slide` (page number `n`) drawn by the slide renderer's own text
/// path onto a transparent image of the notes page (`pres.notes_size`) at `scale` pixels per point.
///
/// Stub: the acceptance tests in `tests/notes_page_text_raster.rs` define the behaviour.
pub fn render_notes_page_text(pres: &Presentation, slide: usize, n: usize, scale: f64) -> Image {
    let _ = (pres, slide, n, scale);
    Image::default()
}
