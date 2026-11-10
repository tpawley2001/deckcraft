//! PowerPoint draws Hebrew in Arial with Arial's own Hebrew glyphs. When the Arial substitute
//! has no Hebrew and another face draws it, Hebrew must still take Arial's advances so lines
//! wrap where PowerPoint wraps them. Expected widths are sums of the advances in PowerPoint's PDF
//! export (font `Widths` arrays, 1/1000 em; no kerning) at 16 pt; space and '.' are 278.

use deckcraft_geom::Rect;
use deckcraft_model::resolve::Ctx;
use deckcraft_model::text::{Bullet, Paragraph, Run, RunProps, TextBody};
use deckcraft_model::{Presentation, Shape, Slide};
use deckcraft_text::{NoFields, Opts, TextLayout, layout};

fn lay_out(text: &str, latin: &str, cs: Option<&str>, bold: bool, italic: bool, width: f64) -> TextLayout {
    let p = Presentation { slides: vec![std::sync::Arc::new(Slide::default())], ..Default::default() };
    let props = RunProps {
        font: Some(latin.into()),
        font_cs: cs.map(Into::into),
        size: Some(16.0),
        bold: Some(bold),
        italic: Some(italic),
        ..Default::default()
    };
    let mut para = Paragraph::default();
    para.props.bullet = Some(Bullet::None);
    para.runs = vec![Run::with(text, props)];
    let body = TextBody { paragraphs: vec![para], ..Default::default() };
    let shape = Shape::table_cell(body.clone());
    let ctx = Ctx::for_slide(&p, &p.slides[0]).expect("slide context");
    layout(&ctx, &shape, &body, &Opts { rect: Rect::new(0.0, 0.0, width, 400.0), fields: &NoFields, prompt_color: None, no_shrink: false })
}

fn line_width(text: &str, latin: &str, cs: Option<&str>, bold: bool, italic: bool) -> f64 {
    let l = lay_out(text, latin, cs, bold, italic, 4000.0);
    assert_eq!(l.lines.len(), 1, "{text:?} should fit on one line");
    let line = &l.lines[0];
    line.extent.1 - line.extent.0
}

/// (text, bold, italic, PowerPoint width pt at 16 pt)
const MEASURED: &[(&str, bool, bool, f64)] = &[
    ("השערה", false, false, 46.98),
    ("השערה", true, false, 48.11),
    ("הבסיס הביולוגי להשערה", true, false, 159.73),
    ("אבגדהוזחטיכלמנסעפצקרשת", false, false, 177.30),
    ("אבגדהוזחטיכלמנסעפצקרשת", true, false, 187.54),
    // Italic has the upright widths.
    ("אבגדהוזחטיכלמנסעפצקרשת", false, true, 177.30),
];

#[test]
fn hebrew_in_arial_takes_powerpoint_widths() {
    for &(text, bold, italic, ppt) in MEASURED {
        let w = line_width(text, "Arial", Some("Arial"), bold, italic);
        assert!((w - ppt).abs() <= 0.5, "{text:?} bold={bold} italic={italic}: {w:.2} pt, PowerPoint {ppt}");
    }
}

#[test]
fn complex_script_slot_picks_the_family() {
    // The run's complex-script font is Arial while its Latin font is something else: Hebrew
    // still advances by Arial's widths.
    let w = line_width("השערה", "Calibri", Some("Arial"), true, false);
    assert!((w - 48.11).abs() <= 0.5, "{w:.2}");
    // Family names are matched case-insensitively.
    let w = line_width("השערה", "Calibri", Some(" arial "), true, false);
    assert!((w - 48.11).abs() <= 0.5, "{w:.2}");
}

#[test]
fn hebrew_wraps_where_powerpoint_does() {
    // 289.78 pt in PowerPoint: one line in a 292 pt column. The layout's default 7.2 pt left and right
    // insets apply, so the box is 292 + 2 * 7.2 = 306.4 pt wide.
    let text = "בתפוח האדמה יש אנזים המזרז פירוק מי חמצן.";
    let l = lay_out(text, "Arial", Some("Arial"), false, false, 306.4);
    assert_eq!(l.lines.len(), 1, "lines: {:?}", l.lines.iter().map(|x| (x.start, x.end)).collect::<Vec<_>>());
}

#[test]
fn latin_arial_is_unchanged_and_not_a_measured_family() {
    // Arial's Latin advances: H 722, e 556, l 222, o 556 -> "Hello" 2278/1000 em = 36.45 pt.
    let w = line_width("Hello", "Arial", Some("Arial"), false, false);
    assert!((w - 36.45).abs() <= 0.5, "{w:.2}");
    // Arial must not join the measured-family list (that list also picks stand-in faces).
    assert!(!deckcraft_fonts::has_measured_widths("Arial"));
}

#[test]
fn hebrew_in_other_families_is_unchanged() {
    let a = line_width("אבגדהוזחטיכלמנסעפצקרשת", "Calibri", Some("Tahoma"), false, false);
    let b = line_width("אבגדהוזחטיכלמנסעפצקרשת", "Calibri", Some("Papyrus"), false, false);
    assert!(a.is_finite() && a > 1.0 && b.is_finite() && b > 1.0, "{a} {b}");
    assert!((a - 177.30).abs() > 0.5 || (b - 177.30).abs() > 0.5, "Arial's table must not apply to other families: {a:.2} {b:.2}");
}
