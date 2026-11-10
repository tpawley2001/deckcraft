//! A Hebrew line in Arial that PowerPoint sets at 289.78 pt stays on one line in a 292 pt column
//! with zero insets (the table draws cells with their own margins), and Hebrew points keep the
//! letter's measured advance.

use deckcraft_geom::Rect;
use deckcraft_model::resolve::Ctx;
use deckcraft_model::text::{Bullet, Paragraph, Run, RunProps, TextBody};
use deckcraft_model::{Presentation, Shape, Slide};
use deckcraft_text::{NoFields, Opts, TextLayout, layout};

fn lay_out(text: &str, width: f64) -> TextLayout {
    let p = Presentation { slides: vec![std::sync::Arc::new(Slide::default())], ..Default::default() };
    let props = RunProps { font: Some("Arial".into()), font_cs: Some("Arial".into()), size: Some(16.0), ..Default::default() };
    let mut para = Paragraph::default();
    para.props.bullet = Some(Bullet::None);
    para.runs = vec![Run::with(text, props)];
    let mut body = TextBody { paragraphs: vec![para], ..Default::default() };
    body.body.inset_l = Some(0.0);
    body.body.inset_r = Some(0.0);
    let shape = Shape::table_cell(body.clone());
    let ctx = Ctx::for_slide(&p, &p.slides[0]).expect("slide context");
    layout(&ctx, &shape, &body, &Opts { rect: Rect::new(0.0, 0.0, width, 400.0), fields: &NoFields, prompt_color: None, no_shrink: false })
}

#[test]
fn hebrew_line_fits_a_column_without_insets() {
    let l = lay_out("בתפוח האדמה יש אנזים המזרז פירוק מי חמצן.", 292.0);
    assert_eq!(l.lines.len(), 1);
    let line = &l.lines[0];
    assert!((line.extent.1 - line.extent.0 - 289.78).abs() <= 0.5, "{:?}", line.extent);
}

#[test]
fn hebrew_points_add_no_advance() {
    // Bet (542) with dagesh and qamats: still 542/1000 em at 16 pt.
    let l = lay_out("\u{05D1}\u{05BC}\u{05B8}", 4000.0);
    let line = &l.lines[0];
    assert!((line.extent.1 - line.extent.0 - 8.672).abs() <= 0.05, "{:?}", line.extent);
}
