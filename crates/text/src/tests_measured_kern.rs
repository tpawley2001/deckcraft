//! Kerned runs in a family with measured widths add the family's measured kern pairs (Arial
//! Black from PowerPoint's PDF export, 1/1000 em), so titles wrap where PowerPoint wraps them.
#![allow(clippy::unwrap_used)]

use super::{Bullet, Ctx, TextBody};
use super::{FontDb, NoFields, Opts, Rect, Shape, TextLayout, layout};
use deckcraft_model::defaults;
use deckcraft_model::{LayoutType, Presentation, Xfrm};

const TOL: f64 = 0.02;
/// Kerning off: a threshold of 0 (no `kern` would inherit the master's threshold).
const OFF: Option<f64> = Some(0.0);

fn setup(text: &str, family: &str, size: f64, kern: Option<f64>, w: f64) -> (Presentation, Shape) {
    let mut p = Presentation::default();
    let kind = defaults::layout_of_kind(&p, LayoutType::TitleAndContent).unwrap();
    let mut s = defaults::new_slide(&mut p, kind).expect("slide");
    let mut body = s.shapes.remove(1);
    body.xfrm = Some(Xfrm::new(0.0, 0.0, w, 2000.0));
    let mut t = TextBody::from_text(text);
    t.body.autofit = None;
    t.body.wrap = Some(true);
    (t.body.inset_l, t.body.inset_t, t.body.inset_r, t.body.inset_b) = (Some(0.0), Some(0.0), Some(0.0), Some(0.0));
    for para in &mut t.paragraphs {
        para.props.bullet = Some(Bullet::None);
        para.props.margin_left = Some(0.0);
        para.props.indent = Some(0.0);
        for r in &mut para.runs {
            r.props.font = Some(family.into());
            r.props.size = Some(size);
            r.props.kern = kern;
        }
    }
    body.text = Some(t);
    s.shapes = vec![body.clone()];
    p.slides = vec![std::sync::Arc::new(s)];
    (p, body)
}

fn lay(text: &str, family: &str, size: f64, kern: Option<f64>, w: f64) -> TextLayout {
    let (p, sh) = setup(text, family, size, kern, w);
    let ctx = Ctx::for_slide(&p, &p.slides[0]).unwrap();
    layout(
        &ctx,
        &sh,
        sh.text.as_ref().unwrap(),
        &Opts { rect: Rect::new(0.0, 0.0, w, 2000.0), fields: &NoFields, prompt_color: None, no_shrink: false },
    )
}

fn width(text: &str, family: &str, size: f64, kern: Option<f64>) -> f64 {
    let l = lay(text, family, size, kern, 5000.0);
    assert_eq!(l.lines.len(), 1, "{text}");
    l.lines[0].extent.1 - l.lines[0].extent.0
}

/// Kerned width minus unkerned width, in points.
fn delta(text: &str, family: &str, size: f64, kern: Option<f64>) -> f64 {
    width(text, family, size, kern) - width(text, family, size, OFF)
}

fn arial_black_installed() -> bool {
    let installed = FontDb::global().face("Arial Black", "Regular").family.eq_ignore_ascii_case("Arial Black");
    if installed {
        eprintln!("skipped: Arial Black is installed, so its own advances and kerning are used");
    }
    installed
}

#[test]
fn kerned_arial_black_adds_measured_pairs() {
    if arial_black_installed() {
        return;
    }
    let cases: &[(&str, f64, Option<f64>, f64)] = &[
        ("Art", 32.0, Some(12.0), 1.600),
        ("Ta", 32.0, Some(12.0), -1.664),
        ("Tr", 40.0, Some(12.0), -1.680),
        ("Yo", 40.0, Some(12.0), -3.440),
        ("Examiners", 32.0, Some(12.0), 0.832),
        ("Art", 10.0, Some(12.0), 0.0),
        ("Art", 32.0, OFF, 0.0),
        ("Ar t", 32.0, Some(12.0), 0.0),
        ("ART", 32.0, Some(12.0), 0.0),
    ];
    for &(text, size, kern, want) in cases {
        let got = delta(text, "Arial Black", size, kern);
        assert!((got - want).abs() <= TOL, "{text} at {size} pt, kern {kern:?}: {got} != {want}");
    }
}

#[test]
fn families_without_a_kern_table_are_unchanged() {
    // Verdana has measured widths but no measured pairs yet: its kerned runs advance by the plain
    // table widths, as before.
    let got = delta("Art", "Verdana", 32.0, Some(12.0));
    assert!(got.abs() <= TOL, "Verdana: {got}");
    // Arial has no measured kern table: the measured pairs never reach it.
    let got = delta("Art", "Arial", 32.0, Some(12.0));
    assert!(got.abs() <= TOL, "Arial: {got}");
}

#[test]
fn kerned_arial_black_title_wraps_like_powerpoint() {
    if arial_black_installed() {
        return;
    }
    let text = "Quality \u{2013} Improving How We Get Prior Art to the Examiners";
    let line = "Get Prior Art to the Examiners";
    let (plain, kerned) = (width(line, "Arial Black", 32.0, OFF), width(line, "Arial Black", 32.0, Some(12.0)));
    assert!(kerned > plain + 0.5, "{plain} {kerned}");
    // Room for the unkerned line but not the kerned one.
    let w = (plain + kerned) / 2.0;
    let unkerned = lay(text, "Arial Black", 32.0, OFF, w).lines.len();
    let with_kern = lay(text, "Arial Black", 32.0, Some(12.0), w).lines.len();
    assert_eq!(with_kern, unkerned + 1, "width {w}");
}
