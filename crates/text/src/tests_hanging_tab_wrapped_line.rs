//! A tab that starts a wrapped line of a hanging-indent paragraph (`marL` 27 pt, `indent` -27 pt)
//! does not take the implicit tab stop at `marL` (#1683): that line already starts at `marL`, so
//! the tab goes on to the next stop (here the default stop at 72 pt), as measured on PowerPoint's
//! PDF export (text after the tab 72.02 pt from the text area's left edge). The first line keeps
//! the implicit stop, and an explicit stop at `marL` is still taken at the wrapped line's start.
use super::{Bullet, Ctx, NoFields, Opts, Rect, TextBody, TextLayout, layout};
use deckcraft_model::defaults;
use deckcraft_model::text::TabStop;
use deckcraft_model::{LayoutType, Presentation, Xfrm};

const MAR_L: f64 = 27.0;

/// One 18 pt paragraph `text` in a box `w` wide, no bullet, `marL` 27 pt, `indent` -27 pt,
/// default tab 72 pt, left tab stops at `stops`.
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
    pp.margin_left = Some(MAR_L);
    pp.indent = Some(-MAR_L);
    pp.default_tab = Some(72.0);
    pp.tabs = Some(stops.iter().map(|&pos| TabStop { pos, align: "l".into() }).collect());
    s.shapes = vec![sh.clone()];
    p.slides = vec![std::sync::Arc::new(s)];
    let ctx = Ctx::for_slide(&p, &p.slides[0]).unwrap();
    let opts = Opts { rect: Rect::new(0.0, 0.0, w, 300.0), fields: &NoFields, prompt_color: None, no_shrink: false };
    layout(&ctx, &sh, sh.text.as_ref().unwrap(), &opts)
}

fn lines(l: &TextLayout) -> Vec<(usize, usize)> {
    l.lines.iter().map(|x| (x.start, x.end)).collect()
}

/// "aaa…a \tb" with enough a's that "a…a " ends past the default stop at 72 pt (so line 1's
/// tab would go to 144), plus the left/right insets of a laid-out box.
fn wrapping_text() -> (String, usize, f64) {
    (1..40).find_map(try_run).expect("an a-run that passes 80 pt")
}

fn try_run(n: usize) -> Option<(String, usize, f64)> {
    let text = format!("{} \tb", "a".repeat(n));
    let l = lay(&text, 2000.0, &[]);
    let end = l.lines[0].edges[n].1 - l.inner.x0; // after the space
    if end <= 80.0 {
        return None;
    }
    assert!(end < 120.0, "test premise: \"a…a \" ends between 80 and 120 pt, got {end}");
    let insets = 2000.0 - (l.inner.x1 - l.inner.x0);
    Some((text, n + 1, insets))
}

#[test]
fn a_moved_down_tab_on_a_wrapped_line_goes_past_the_hanging_indent() {
    // Text area 125 pt wide: line 1's tab (next stop 144) cannot fit and moves down; line 2
    // starts at marL 27 with the tab, which goes to the default stop at 72 (PowerPoint), not 27.
    let (text, tab, insets) = wrapping_text();
    let l = lay(&text, 125.0 + insets, &[]);
    assert_eq!(l.lines.len(), 2, "{:?}", lines(&l));
    assert_eq!(l.lines[1].start, tab, "the tab starts the second line: {:?}", lines(&l));
    let b = l.lines[1].edges[1].0 - l.inner.x0;
    assert!((b - 72.0).abs() < 0.5, "\"b\" at the default stop 72 pt on line 2, got {b}");
}

#[test]
fn an_explicit_stop_at_the_hanging_indent_is_still_taken_on_the_wrapped_line() {
    // Same text with an explicit left stop at 27 pt: line 2's tab stays at 27 (D0271 rule).
    let (text, tab, insets) = wrapping_text();
    let l = lay(&text, 125.0 + insets, &[MAR_L]);
    assert_eq!(l.lines.len(), 2, "{:?}", lines(&l));
    assert_eq!(l.lines[1].start, tab, "{:?}", lines(&l));
    let b = l.lines[1].edges[1].0 - l.inner.x0;
    assert!((b - MAR_L).abs() < 0.5, "\"b\" at the explicit stop 27 pt on line 2, got {b}");
}

#[test]
fn the_first_line_still_tabs_to_the_hanging_indent() {
    // Unchanged: the first line starts at 0, left of marL, so its leading tab lands on marL.
    let l = lay("\tword", 2000.0, &[]);
    assert_eq!(l.lines.len(), 1, "{:?}", lines(&l));
    let w = l.lines[0].edges[1].0 - l.inner.x0;
    assert!((w - MAR_L).abs() < 0.5, "\"word\" at marL 27 pt, got {w}");
}
