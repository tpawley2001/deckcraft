//! Trailing spaces and line alignment, by box wrapping. Measured from PowerPoint's PDF export of
//! real decks: in a box that does not wrap (`wrap="none"`), a centred paragraph's trailing spaces
//! count toward the centred width (16 pt "Hodgkin Diseases, " starts half a 4.0 pt space further
//! left than visible-text centring; two spaces, twice that), and right-aligned text keeps its
//! trailing spaces inside the right edge. In a box that wraps, a right-aligned line's trailing
//! spaces hang past the right edge: the visible text ends at the edge (44 pt "Goals " ends one
//! 12.2 pt space further right than when the space is counted). Wrapping centred lines keep
//! centring on the visible text (tests_center_trailing_space.rs).

use super::{Ctx, NoFields, Opts, Rect, Shape, TextBody, TextLayout, layout};
use deckcraft_model::defaults;
use deckcraft_model::text::{Align, BodyProps, Paragraph, Run, RunKind};
use deckcraft_model::{LayoutType, Presentation, Xfrm};

const W: f64 = 600.0;
const TOL: f64 = 0.05;

fn brk() -> Run {
    Run { text: String::new(), props: Default::default(), kind: RunKind::Break, field_id: None, field_ppr: None }
}

/// One paragraph made of `runs`, 36 pt Arial, aligned `align`, in a zero-inset box that wraps or not.
fn lay(runs: Vec<Run>, align: Align, wrap: bool) -> TextLayout {
    let mut p = Presentation::default();
    let lay = defaults::layout_of_kind(&p, LayoutType::TitleAndContent).unwrap();
    let mut s = defaults::new_slide(&mut p, lay).expect("slide");
    let mut sh: Shape = s.shapes.remove(1);
    sh.xfrm = Some(Xfrm::new(0.0, 0.0, W, 300.0));
    let mut tb = TextBody::from_text("");
    tb.body = BodyProps {
        inset_l: Some(0.0),
        inset_t: Some(0.0),
        inset_r: Some(0.0),
        inset_b: Some(0.0),
        wrap: Some(wrap),
        ..tb.body.clone()
    };
    let mut para = Paragraph { runs, ..Default::default() };
    para.props.align = Some(align);
    para.props.indent = Some(0.0);
    para.props.margin_left = Some(0.0);
    para.props.bullet = Some(deckcraft_model::text::Bullet::None);
    for r in &mut para.runs {
        r.props.size = Some(36.0);
        r.props.font = Some("Arial".into());
    }
    tb.paragraphs = vec![para];
    sh.text = Some(tb);
    s.shapes = vec![sh.clone()];
    p.slides = vec![std::sync::Arc::new(s)];
    let ctx = Ctx::for_slide(&p, &p.slides[0]).unwrap();
    let opts = Opts { rect: Rect::new(0.0, 0.0, W, 300.0), fields: &NoFields, prompt_color: None, no_shrink: false };
    layout(&ctx, &sh, sh.text.as_ref().unwrap(), &opts)
}

fn line_x(l: &TextLayout, i: usize) -> f64 {
    l.lines[i].caret_x[0]
}

/// Advance of the last character of line 0 (a space in these tests).
fn last_adv(l: &TextLayout) -> f64 {
    let c = &l.lines[0].caret_x;
    assert!(c.len() >= 2);
    c[c.len() - 1] - c[c.len() - 2]
}

#[test]
fn non_wrapping_centred_paragraph_counts_its_trailing_space() {
    let with = lay(vec![Run::new("Hodgkin Diseases, ")], Align::Center, false);
    let without = lay(vec![Run::new("Hodgkin Diseases,")], Align::Center, false);
    let sp = last_adv(&with);
    assert!(sp > 5.0, "space advance {sp}");
    let (a, b) = (line_x(&with, 0), line_x(&without, 0));
    assert!((a - (b - sp / 2.0)).abs() <= TOL, "non-wrapping centred text with a trailing space starts at {a}; expected {} (half a space left of {b})", b - sp / 2.0);
}

#[test]
fn non_wrapping_centred_paragraph_counts_two_trailing_spaces() {
    let with = lay(vec![Run::new("Stress and Addiction "), Run::new(" ")], Align::Center, false);
    let without = lay(vec![Run::new("Stress and Addiction")], Align::Center, false);
    let sp = last_adv(&with);
    let (a, b) = (line_x(&with, 0), line_x(&without, 0));
    assert!((a - (b - sp)).abs() <= TOL, "two trailing spaces: starts at {a}; expected {}", b - sp);
}

#[test]
fn wrapping_right_aligned_paragraph_hangs_its_trailing_space() {
    let with = lay(vec![Run::new("Goals ")], Align::Right, true);
    let without = lay(vec![Run::new("Goals")], Align::Right, true);
    let (a, b) = (line_x(&with, 0), line_x(&without, 0));
    assert!((a - b).abs() <= TOL, "right-aligned 'Goals ' starts at {a}, 'Goals' at {b}: the visible text should end at the edge");
    // The visible text ends at the right edge; the space sits past it.
    let c = &with.lines[0].caret_x;
    assert!((c[5] - W).abs() <= TOL, "visible text ends at {}, edge {W}", c[5]);
}

#[test]
fn wrapping_right_aligned_line_hangs_space_before_break() {
    let with = lay(vec![Run::new("Goals "), brk(), Run::new("Next")], Align::Right, true);
    let without = lay(vec![Run::new("Goals"), brk(), Run::new("Next")], Align::Right, true);
    assert!(with.lines.len() >= 2 && without.lines.len() >= 2);
    let (a, b) = (line_x(&with, 0), line_x(&without, 0));
    assert!((a - b).abs() <= TOL, "right-aligned line before a break starts at {a}, without the space at {b}");
    assert!((line_x(&with, 1) - line_x(&without, 1)).abs() <= TOL);
}

#[test]
fn non_wrapping_right_aligned_paragraph_keeps_its_trailing_space_inside() {
    let with = lay(vec![Run::new("Goals ")], Align::Right, false);
    let without = lay(vec![Run::new("Goals")], Align::Right, false);
    let sp = last_adv(&with);
    let (a, b) = (line_x(&with, 0), line_x(&without, 0));
    assert!((a - (b - sp)).abs() <= TOL, "non-wrapping right-aligned 'Goals ' starts at {a}; expected {}", b - sp);
}

#[test]
fn left_aligned_is_unaffected_either_way() {
    for wrap in [true, false] {
        let l = lay(vec![Run::new("Goals ")], Align::Left, wrap);
        assert!((line_x(&l, 0) - l.inner.x0).abs() <= TOL);
    }
}
