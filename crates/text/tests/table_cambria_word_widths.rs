//! Word advances of 12 pt Cambria table text, laid out as a table cell in a deck whose
//! `defaultTextStyle` kerns from 12 pt, against the widths PowerPoint produced
//! (`table_cambria_widths.rs`).
//!
//! With Cambria itself installed every word lands within ±0.4 pt of PowerPoint, kerned or not.
//! Drawn with the craft-fonts Caladea the words advance by PowerPoint's measured Cambria widths
//! (`deckcraft_fonts` core widths), so they land within the same ±0.4 pt.

#[path = "table_cambria_widths.rs"]
mod measured;

use deckcraft_geom::Rect;
use deckcraft_model::resolve::Ctx;
use deckcraft_model::text::{Bullet, LevelStyle, Paragraph, Run, RunProps, TextBody};
use deckcraft_model::{Presentation, Shape, Slide};
use deckcraft_text::{NoFields, Opts, layout};
use measured::POWERPOINT_WIDTHS;

/// Family of the face drawing `word` and its advance in points, laid out as table cell text.
fn cell_word(word: &str, bold: bool) -> (String, f64) {
    let mut p = Presentation::default();
    // The deck's text defaults kern from 12 pt on every level; the run sets no `kern`.
    for l in 0..9 {
        p.default_text_style.set(l, LevelStyle { run: RunProps { kern: Some(12.0), ..Default::default() }, ..Default::default() });
    }
    p.slides = vec![std::sync::Arc::new(Slide::default())];
    let props = RunProps { font: Some("Cambria".into()), size: Some(12.0), bold: Some(bold), ..Default::default() };
    let mut para = Paragraph::default();
    para.props.bullet = Some(Bullet::None);
    para.runs = vec![Run::with(word, props)];
    let body = TextBody { paragraphs: vec![para], ..Default::default() };
    let cell = Shape::table_cell(body.clone());
    let ctx = Ctx::for_slide(&p, &p.slides[0]).expect("slide context");
    let l = layout(&ctx, &cell, &body, &Opts { rect: Rect::new(0.0, 0.0, 2000.0, 100.0), fields: &NoFields, prompt_color: None, no_shrink: false });
    let family = l.runs.first().map(|r| r.face.family.clone()).unwrap_or_default();
    let line = l.lines.first().expect("one line");
    (family, line.extent.1 - line.extent.0)
}

#[test]
fn cambria_cell_words_match_powerpoint_widths() {
    for &(word, bold, ppt) in POWERPOINT_WIDTHS {
        let (family, w) = cell_word(word, bold);
        match family.as_str() {
            "Cambria" => assert!((w - ppt).abs() <= 0.4, "{word}: {w:.2} pt in Cambria, PowerPoint {ppt}"),
            "Caladea" => assert!((w - ppt).abs() <= 0.4, "{word}: {w:.2} pt in Caladea, PowerPoint {ppt}"),
            other => eprintln!("skipped {word}: drawn in {other:?}, neither Cambria nor Caladea"),
        }
    }
}
