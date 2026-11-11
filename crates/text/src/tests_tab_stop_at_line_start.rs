//! A tab that starts a wrapped line takes an explicit tab stop at that line's start position, as
//! measured in PowerPoint: with `marL` 0 and a stop at 0, the word glued to the tab starts at the
//! left margin instead of the next default stop.
use super::{Bullet, Ctx, NoFields, Opts, Rect, TextBody, TextLayout, layout};
use deckcraft_model::defaults;
use deckcraft_model::text::TabStop;
use deckcraft_model::{LayoutType, Presentation, Xfrm};

/// One 18 pt paragraph `text` in a box `w` wide, no bullet, no indent, default tab 72 pt, left
/// tab stops at `stops`.
fn lay(text: &str, w: f64, stops: &[f64]) -> TextLayout {
    let mut p = Presentation::default();
    let lay = defaults::layout_of_kind(&p, LayoutType::TitleAndContent).unwrap();
    let mut s = defaults::new_slide(&mut p, lay).expect("slide");
    let mut sh = s.shapes.remove(1);
    sh.xfrm = Some(Xfrm::new(0.0, 0.0, w, 300.0));
    sh.text = Some(TextBody::from_text(text));
    let para = &mut sh.text.as_mut().unwrap().paragraphs[0];
    for r in &mut para.runs {
        r.props.size = Some(18.0);
    }
    let pp = &mut para.props;
    pp.bullet = Some(Bullet::None);
    pp.margin_left = Some(0.0);
    pp.indent = Some(0.0);
    pp.default_tab = Some(72.0);
    pp.tabs = Some(stops.iter().map(|&pos| TabStop { pos, align: "l".into() }).collect());
    s.shapes = vec![sh.clone()];
    p.slides = vec![std::sync::Arc::new(s)];
    let ctx = Ctx::for_slide(&p, &p.slides[0]).unwrap();
    let opts = Opts { rect: Rect::new(0.0, 0.0, w, 300.0), fields: &NoFields, prompt_color: None, no_shrink: false };
    layout(&ctx, &sh, sh.text.as_ref().unwrap(), &opts)
}

/// Width of chars `a..b` of a one-line layout of `text`.
fn span(text: &str, a: usize, b: usize) -> f64 {
    let l = lay(text, 2000.0, &[]);
    l.lines[0].edges[b - 1].1 - l.lines[0].edges[a].0
}

/// Box width whose text area ends `extra` pt past the first default stop (72 pt).
fn width_for(text: &str, extra: f64) -> f64 {
    let wide = lay(text, 2000.0, &[]);
    let insets = 2000.0 - (wide.inner.x1 - wide.inner.x0);
    72.0 + extra + insets
}

fn lines(l: &TextLayout) -> Vec<(usize, usize)> {
    l.lines.iter().map(|x| (x.start, x.end)).collect()
}

#[test]
fn a_stop_at_zero_puts_the_wrapped_word_at_the_margin() {
    // "aaaa \tbbbb", stop at 0: on line 1 the tab is past 0, so it reaches the default stop at
    // 72 pt where "bbbb" does not fit; the tab wraps with "bbbb", and on line 2 the stop at 0
    // counts, so "bbbb" starts at the left margin (PowerPoint).
    let text = "aaaa \tbbbb";
    assert!(span(text, 0, 5) < 72.0, "test premise: \"aaaa \" ends before the first default stop");
    let w = width_for(text, span(text, 6, 10) / 2.0);
    let l = lay(text, w, &[0.0]);
    assert_eq!(l.lines.len(), 2, "{:?}", lines(&l));
    assert_eq!(l.lines[1].start, 5, "the tab starts the second line: {:?}", lines(&l));
    let b = l.lines[1].edges[1].0 - l.inner.x0;
    assert!(b.abs() < 0.01, "\"bbbb\" at the left margin of line 2, got {b}");
}

#[test]
fn a_stop_at_zero_wins_over_a_later_stop_on_the_wrapped_line() {
    // Stops at 0 and 50: line 2's tab stays at 0 rather than moving to 50.
    let text = "x yy \tzzzz";
    assert!(span(text, 0, 5) < 50.0, "test premise: \"x yy \" ends before the stop at 50");
    // Line 1: the tab goes to 50; leave less room than "zzzz" needs after it.
    let wide = lay(text, 2000.0, &[]);
    let insets = 2000.0 - (wide.inner.x1 - wide.inner.x0);
    let w = 50.0 + span(text, 6, 10) / 2.0 + insets;
    let l = lay(text, w, &[0.0, 50.0]);
    assert_eq!(l.lines.len(), 2, "{:?}", lines(&l));
    assert_eq!(l.lines[1].start, 5, "{:?}", lines(&l));
    let z = l.lines[1].edges[1].0 - l.inner.x0;
    assert!(z.abs() < 0.01, "\"zzzz\" at the left margin of line 2, got {z}");
}

#[test]
fn without_a_stop_at_zero_the_wrapped_word_keeps_the_first_default_stop() {
    // Control (unchanged behaviour): no explicit stop, so line 2's tab goes to 72 pt.
    let text = "aaaa \tbbbb";
    let w = width_for(text, span(text, 6, 10) / 2.0);
    let l = lay(text, w, &[]);
    assert_eq!(l.lines.len(), 2, "{:?}", lines(&l));
    let b = l.lines[1].edges[1].0 - l.inner.x0;
    assert!((b - 72.0).abs() < 0.01, "\"bbbb\" at 72 pt, got {b}");
}

#[test]
fn a_tab_on_the_first_line_still_skips_a_stop_behind_it() {
    // The stop at 0 is behind the tab on line 1; it reaches the default stop at 72 pt.
    let text = "aaaa \tbbbb";
    let l = lay(text, 2000.0, &[0.0]);
    assert_eq!(l.lines.len(), 1, "{:?}", lines(&l));
    let b = l.lines[0].edges[6].0 - l.inner.x0;
    assert!((b - 72.0).abs() < 0.01, "\"bbbb\" at 72 pt, got {b}");
}
