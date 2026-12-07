//! Percentage space before / after (`a:spcBef` / `a:spcAft` with `a:spcPct`) is measured from the
//! largest text on the line it touches: the first line for space before, the last line for space
//! after. Measured from PowerPoint's PDF export of a legacy deck (80 % line spacing, 20 % before,
//! 16 pt and 28 pt runs mixed in one paragraph): a paragraph that starts with a 16 pt run and then
//! has a 28 pt run sits 33.6 pt below the previous line in PowerPoint, 2.9 pt more than when the space
//! before is taken from the 16 pt run (0.2 x 1.2 x (28 - 16) = 2.88 pt). Space after mirrors it
//! (unverified: most likely). Each test compares the same deck with the spacing at 0 and at 20 %.

use super::{Ctx, NoFields, Opts, Rect, Shape, TextBody, TextLayout, layout};
use deckcraft_model::defaults;
use deckcraft_model::text::{BodyProps, Bullet, Paragraph, Run, RunKind, RunProps, Spacing};
use deckcraft_model::{LayoutType, Presentation, Xfrm};

/// One run: text and size; an empty text with `brk` is a line break.
#[derive(Clone, Copy)]
struct R(&'static str, f64, bool);

fn para(runs: &[R], before: f64, after: f64) -> Paragraph {
    let mut p = Paragraph::new("");
    p.runs = runs
        .iter()
        .map(|r| {
            let props = RunProps { size: Some(r.1), font: Some("Arial".into()), bold: Some(false), ..RunProps::default() };
            if r.2 { Run { text: String::new(), props, kind: RunKind::Break, field_id: None, field_ppr: None } } else { Run::with(r.0, props) }
        })
        .collect();
    p.props.indent = Some(0.0);
    p.props.margin_left = Some(0.0);
    p.props.bullet = Some(Bullet::None);
    p.props.line_spacing = Some(Spacing::Pct(0.8));
    p.props.space_before = Some(Spacing::Pct(before));
    p.props.space_after = Some(Spacing::Pct(after));
    p
}

fn lay(paras: Vec<Paragraph>) -> TextLayout {
    let mut p = Presentation::default();
    let lay = defaults::layout_of_kind(&p, LayoutType::TitleAndContent).expect("layout");
    let mut s = defaults::new_slide(&mut p, lay).expect("slide");
    let mut sh: Shape = s.shapes.remove(1);
    sh.xfrm = Some(Xfrm::new(0.0, 0.0, 600.0, 500.0));
    let mut tb = TextBody::from_text("");
    tb.paragraphs = paras;
    tb.body = BodyProps {
        inset_l: Some(7.2),
        inset_t: Some(3.6),
        inset_r: Some(7.2),
        inset_b: Some(3.6),
        wrap: Some(true),
        anchor: Some(deckcraft_model::text::Anchor::Top),
        ..tb.body.clone()
    };
    sh.text = Some(tb);
    s.shapes = vec![sh.clone()];
    p.slides = vec![std::sync::Arc::new(s)];
    let ctx = Ctx::for_slide(&p, &p.slides[0]).expect("ctx");
    let opts = Opts { rect: Rect::new(0.0, 0.0, 600.0, 500.0), fields: &NoFields, prompt_color: None, no_shrink: false };
    layout(&ctx, &sh, sh.text.as_ref().expect("text"), &opts)
}

const SMALL: R = R("PRINT FIELD: ", 16.0, false);
const LARGE: R = R("[WORKLOAD", 28.0, false);
const BRK: R = R("", 16.0, true);

/// How far the line at `line` moves down when paragraph 2's space before goes from 0 to 20 %.
fn before_shift(second: &[R], line: usize) -> f64 {
    let first = [SMALL];
    let at = |pct: f64| lay(vec![para(&first, 0.0, 0.0), para(second, pct, 0.0)]).lines[line].top;
    at(0.2) - at(0.0)
}

fn close(got: f64, want: f64, what: &str) {
    assert!((got - want).abs() < 0.01, "{what}: space was {got:.3} pt, PowerPoint's rule gives {want:.3} pt");
}

#[test]
fn space_before_pct_uses_the_largest_run_on_the_first_line() {
    close(before_shift(&[SMALL, LARGE], 1), 0.2 * 1.2 * 28.0, "16 pt run then 28 pt run");
}

#[test]
fn space_before_pct_unchanged_when_the_large_run_is_first() {
    close(before_shift(&[LARGE, SMALL], 1), 0.2 * 1.2 * 28.0, "28 pt run then 16 pt run");
}

#[test]
fn space_before_pct_single_size() {
    close(before_shift(&[SMALL], 1), 0.2 * 1.2 * 16.0, "16 pt only");
}

#[test]
fn space_before_pct_ignores_a_large_run_on_a_later_line() {
    let l = lay(vec![para(&[SMALL], 0.0, 0.0), para(&[SMALL, BRK, LARGE], 0.2, 0.0)]);
    assert_eq!(l.lines.len(), 3, "the break puts the 28 pt run on its own line");
    close(before_shift(&[SMALL, BRK, LARGE], 1), 0.2 * 1.2 * 16.0, "28 pt run only on the second line");
}

#[test]
fn space_after_pct_uses_the_largest_run_on_the_last_line() {
    let at = |pct: f64| lay(vec![para(&[SMALL, LARGE], 0.0, pct), para(&[SMALL], 0.0, 0.0)]).lines[1].top;
    close(at(0.2) - at(0.0), 0.2 * 1.2 * 28.0, "first paragraph 16 pt then 28 pt, 20 % after");
}
