//! Word advances of 12 pt Cambria table text, laid out as a table cell in a deck whose
//! `defaultTextStyle` kerns from 12 pt, against the widths PowerPoint produced
//! (`table_cambria_widths.rs`).
//!
//! With Cambria itself installed every word lands within ±0.4 pt of PowerPoint, kerned or not.
//! Drawn with the craft-fonts Caladea (1.001) the regular words come out 3–5 % narrower and the
//! bold ones 1–2 %: that release's advances differ from Cambria's, so the gap is in the font
//! input, not in style resolution or shaping (docs/gaps.md). That case pins the widths we draw
//! today, so a metric-compatible Caladea shows up here as a failure to update.

#[path = "table_cambria_widths.rs"]
mod measured;

use deckcraft_geom::Rect;
use deckcraft_model::resolve::Ctx;
use deckcraft_model::text::{Bullet, LevelStyle, Paragraph, Run, RunProps, TextBody};
use deckcraft_model::{Presentation, Shape, Slide};
use deckcraft_text::{NoFields, Opts, layout};
use measured::POWERPOINT_WIDTHS;

/// The widths the craft-fonts Caladea 1.001 gives the same words (DeckCraft's PDF export).
const CALADEA_1_001_WIDTHS: &[f64] = &[63.46, 52.22, 30.82, 60.97, 94.66, 77.83];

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
    for (i, &(word, bold, ppt)) in POWERPOINT_WIDTHS.iter().enumerate() {
        let (family, w) = cell_word(word, bold);
        match family.as_str() {
            "Cambria" => assert!((w - ppt).abs() <= 0.4, "{word}: {w:.2} pt in Cambria, PowerPoint {ppt}"),
            "Caladea" => {
                let ours = CALADEA_1_001_WIDTHS.get(i).copied().unwrap_or_default();
                assert!((w - ours).abs() <= 0.05, "{word}: {w:.2} pt in Caladea (was {ours}, PowerPoint {ppt}): update docs/gaps.md");
            }
            other => eprintln!("skipped {word}: drawn in {other:?}, neither Cambria nor Caladea"),
        }
    }
}
