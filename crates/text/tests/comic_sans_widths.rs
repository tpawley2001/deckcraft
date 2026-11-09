#![allow(clippy::field_reassign_with_default)]
//! Comic Sans MS is installed with Windows, so PowerPoint draws it as itself. When it isn't
//! installed here, its text must still take PowerPoint's advance widths, so lines break and centre
//! where PowerPoint puts them. Expected widths are sums of the advances in PowerPoint's PDF export
//! (font `Widths` arrays, 1/1000 em; no kerning). Italic has the upright widths there.

use deckcraft_geom::Rect;
use deckcraft_model::resolve::Ctx;
use deckcraft_model::text::{Bullet, Paragraph, Run, RunProps, TextBody};
use deckcraft_model::{Presentation, Shape, Slide};
use deckcraft_text::{NoFields, Opts, TextLayout, layout};

fn lay_out(text: &str, family: &str, size: f64, bold: bool, italic: bool, width: f64) -> TextLayout {
    let mut p = Presentation::default();
    p.slides = vec![std::sync::Arc::new(Slide::default())];
    let props = RunProps { font: Some(family.into()), size: Some(size), bold: Some(bold), italic: Some(italic), ..Default::default() };
    let mut para = Paragraph::default();
    para.props.bullet = Some(Bullet::None);
    para.runs = vec![Run::with(text, props)];
    let body = TextBody { paragraphs: vec![para], ..Default::default() };
    let shape = Shape::table_cell(body.clone());
    let ctx = Ctx::for_slide(&p, &p.slides[0]).expect("slide context");
    layout(&ctx, &shape, &body, &Opts { rect: Rect::new(0.0, 0.0, width, 400.0), fields: &NoFields, prompt_color: None, no_shrink: false })
}

fn line_width(text: &str, family: &str, size: f64, bold: bool, italic: bool) -> f64 {
    let l = lay_out(text, family, size, bold, italic, 4000.0);
    assert_eq!(l.lines.len(), 1, "{text:?} should fit on one line");
    let line = &l.lines[0];
    line.extent.1 - line.extent.0
}

/// (text, bold, italic, size pt, PowerPoint width pt)
const MEASURED: &[(&str, bool, bool, f64, f64)] = &[
    ("I have NO answers!", false, false, 44.0, 401.32),
    ("Your Mileage May Vary !", false, false, 44.0, 495.00),
    ("Public perception is key!", false, false, 32.0, 357.54),
    ("Divided We Fall", true, false, 44.0, 337.88),
    ("This is a group exercise!", true, true, 32.0, 382.66),
];

#[test]
fn comic_sans_lines_take_powerpoint_widths() {
    for &(text, bold, italic, size, ppt) in MEASURED {
        let w = line_width(text, "Comic Sans MS", size, bold, italic);
        assert!((w - ppt).abs() <= 0.5, "{text:?} bold={bold} italic={italic} {size} pt: {w:.2} pt, PowerPoint {ppt}");
    }
}

#[test]
fn family_name_is_case_insensitive() {
    let w = line_width("I have NO answers!", "comic sans ms", 44.0, false, false);
    assert!((w - 401.32).abs() <= 0.5, "{w:.2}");
}

#[test]
fn comic_sans_wraps_where_powerpoint_does() {
    // "Only YOU have the answer!" is 557.70 pt at 44 pt; a box 20 pt narrower breaks before "answer!".
    let text = "Only YOU have the answer!";
    let l = lay_out(text, "Comic Sans MS", 44.0, false, false, 557.70 - 20.0);
    assert_eq!(l.lines.len(), 2, "lines: {:?}", l.lines.iter().map(|x| (x.start, x.end)).collect::<Vec<_>>());
    let second: String = text.chars().skip(l.lines[1].start).take(l.lines[1].end - l.lines[1].start).collect();
    assert_eq!(second.trim(), "answer!");
}

#[test]
fn characters_missing_from_the_table_get_a_positive_advance() {
    let w = line_width("é", "Comic Sans MS", 44.0, false, false);
    assert!(w.is_finite() && w > 1.0, "{w}");
    let ww = line_width("aéa", "Comic Sans MS", 44.0, false, false);
    assert!(ww > w, "{ww} vs {w}");
}

#[test]
fn other_missing_families_are_unchanged() {
    for text in ["I have NO answers!", "Divided We Fall"] {
        let papyrus = line_width(text, "Papyrus", 44.0, false, false);
        let calibri = line_width(text, "Calibri", 44.0, false, false);
        assert!((papyrus - calibri).abs() < 0.01, "{text:?}: Papyrus {papyrus:.2} vs Calibri {calibri:.2}");
    }
}
