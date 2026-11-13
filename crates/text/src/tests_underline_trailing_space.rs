//! Underlined spaces at the end of a line draw no underline. Measured from PowerPoint's PDF export
//! of a legacy deck: a 44 pt Arial title "Gerasimos Papanastasatos, Greece" whose last run is one
//! underlined space draws no underline after "Greece". Spaces between words stay underlined.

use super::{Ctx, NoFields, Opts, Rect, Shape, TextBody, TextLayout, layout};
use deckcraft_model::defaults;
use deckcraft_model::text::{Align, BodyProps, Paragraph, Run, RunKind};
use deckcraft_model::{LayoutType, Presentation, Xfrm};

fn brk() -> Run {
    Run { text: String::new(), props: Default::default(), kind: RunKind::Break, field_id: None, field_ppr: None }
}

fn u(text: &str) -> Run {
    let mut r = Run::new(text);
    r.props.underline = Some("sng".into());
    r
}

/// One left-aligned paragraph made of `runs`, 44 pt Arial, in a zero-inset wrapping box `w` wide.
fn lay(runs: Vec<Run>, w: f64) -> TextLayout {
    let mut p = Presentation::default();
    let lay = defaults::layout_of_kind(&p, LayoutType::TitleAndContent).unwrap();
    let mut s = defaults::new_slide(&mut p, lay).expect("slide");
    let mut sh: Shape = s.shapes.remove(1);
    sh.xfrm = Some(Xfrm::new(0.0, 0.0, w, 400.0));
    let mut tb = TextBody::from_text("");
    tb.body = BodyProps { inset_l: Some(0.0), inset_t: Some(0.0), inset_r: Some(0.0), inset_b: Some(0.0), wrap: Some(true), ..tb.body.clone() };
    let mut para = Paragraph { runs, ..Default::default() };
    para.props.align = Some(Align::Left);
    para.props.indent = Some(0.0);
    para.props.margin_left = Some(0.0);
    para.props.bullet = Some(deckcraft_model::text::Bullet::None);
    for r in &mut para.runs {
        r.props.size = Some(44.0);
        r.props.font = Some("Arial".into());
    }
    tb.paragraphs = vec![para];
    sh.text = Some(tb);
    s.shapes = vec![sh.clone()];
    p.slides = vec![std::sync::Arc::new(s)];
    let ctx = Ctx::for_slide(&p, &p.slides[0]).unwrap();
    let opts = Opts { rect: Rect::new(0.0, 0.0, w, 400.0), fields: &NoFields, prompt_color: None, no_shrink: false };
    layout(&ctx, &sh, sh.text.as_ref().unwrap(), &opts)
}

/// Underline decorations (drawn in front, near the baseline; these tests have no strikethrough) of line `i`: (x0, x1) pieces.
fn underlines(l: &TextLayout, i: usize) -> Vec<(f64, f64)> {
    let line = &l.lines[i];
    l.decos.iter().filter(|d| !d.behind && ((d.rect.y0 + d.rect.y1) / 2.0 - line.baseline).abs() < 20.0).map(|d| (d.rect.x0, d.rect.x1)).collect()
}

fn right(v: &[(f64, f64)]) -> f64 {
    v.iter().map(|p| p.1).fold(f64::MIN, f64::max)
}

#[test]
fn paragraph_final_underlined_space_draws_nothing() {
    // "Greece" plain, then one underlined space ending the paragraph (the measured deck).
    let l = lay(vec![Run::new("Papanastasatos, Greece"), u(" ")], 1000.0);
    assert_eq!(l.lines.len(), 1);
    let d = underlines(&l, 0);
    assert!(d.is_empty(), "PowerPoint draws no underline under a paragraph's trailing space; got {d:?}");
}

#[test]
fn underlined_word_with_trailing_space_stops_at_the_word() {
    let with = lay(vec![u("Greece ")], 1000.0);
    let without = lay(vec![u("Greece")], 1000.0);
    let (a, b) = (right(&underlines(&with, 0)), right(&underlines(&without, 0)));
    assert!(b > 50.0, "the word itself is underlined ({b})");
    assert!((a - b).abs() <= 0.05, "underline ends at {a} with a trailing space, {b} without: PowerPoint stops at the word");
}

#[test]
fn spaces_between_words_stay_underlined() {
    let l = lay(vec![u("Greece  Greece")], 1000.0);
    let one = lay(vec![u("Greece")], 1000.0);
    let d = underlines(&l, 0);
    let w1 = right(&underlines(&one, 0));
    // The gap after the first word is covered: some piece spans the point just past "Greece".
    let gap = w1 + 3.0;
    assert!(d.iter().any(|p| p.0 <= gap && p.1 >= gap), "mid-line spaces keep their underline: {d:?}");
    assert!(right(&d) > 2.0 * w1, "the second word is underlined too: {d:?}");
}

#[test]
fn trailing_space_before_a_line_break_draws_nothing() {
    // Unverified (most likely, same rule as the paragraph end): a line ending in a soft break.
    let with = lay(vec![u("Greece "), brk(), u("Athens")], 1000.0);
    let without = lay(vec![u("Greece"), brk(), u("Athens")], 1000.0);
    assert!(with.lines.len() >= 2);
    let (a, b) = (right(&underlines(&with, 0)), right(&underlines(&without, 0)));
    assert!((a - b).abs() <= 0.05, "line 1 underline ends at {a}, {b} without the space");
}

#[test]
fn wrapped_line_trailing_space_draws_nothing() {
    // Unverified (most likely): a line that wraps at a space. Box fits "Greece Athens" only on two lines.
    let one = lay(vec![u("Greece")], 1000.0);
    let w1 = right(&underlines(&one, 0));
    let l = lay(vec![u("Greece Athens")], w1 + 30.0);
    assert!(l.lines.len() >= 2, "wraps after the space");
    let a = right(&underlines(&l, 0));
    assert!((a - w1).abs() <= 0.05, "wrapped line underline ends at {a}, the word ends at {w1}");
}
