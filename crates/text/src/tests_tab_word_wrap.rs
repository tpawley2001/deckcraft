//! Line breaking around tabs, measured in PowerPoint: a tab directly followed by a word wraps
//! together with that word (the word lands on the next line's first tab stop), while a tab
//! followed by spaces stays on the line and only the word wraps.
use super::{Bullet, Ctx, NoFields, Opts, Rect, TextBody, TextLayout, layout};
use deckcraft_model::defaults;
use deckcraft_model::{LayoutType, Presentation, Xfrm};

/// One 18 pt paragraph `text` in a box `w` wide, no bullet, no indent, default tab 72 pt.
fn lay(text: &str, w: f64) -> TextLayout {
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
    pp.tabs = Some(vec![]);
    s.shapes = vec![sh.clone()];
    p.slides = vec![std::sync::Arc::new(s)];
    let ctx = Ctx::for_slide(&p, &p.slides[0]).unwrap();
    layout(
        &ctx,
        &sh,
        sh.text.as_ref().unwrap(),
        &Opts { rect: Rect::new(0.0, 0.0, w, 300.0), fields: &NoFields, prompt_color: None, no_shrink: false },
    )
}

/// Box width whose text area ends `extra` pt past the first default stop (72 pt).
fn width_for(text: &str, extra: f64) -> f64 {
    let wide = lay(text, 2000.0);
    let insets = 2000.0 - (wide.inner.x1 - wide.inner.x0);
    72.0 + extra + insets
}

/// Width of chars `a..b` of a one-line layout of `text`.
fn span(text: &str, a: usize, b: usize) -> f64 {
    let l = lay(text, 2000.0);
    l.lines[0].edges[b - 1].1 - l.lines[0].edges[a].0
}

fn lines(l: &TextLayout) -> Vec<(usize, usize)> {
    l.lines.iter().map(|x| (x.start, x.end)).collect()
}

#[test]
fn a_tab_glued_to_a_word_that_does_not_fit_wraps_with_it() {
    // "aaaa \tbbbb": the tab reaches the stop at 72 pt, but "bbbb" no longer fits after it.
    // PowerPoint breaks before the tab: line 2 starts with the tab, "bbbb" sits at the first stop.
    let text = "aaaa \tbbbb";
    assert!(span(text, 0, 5) < 72.0, "test premise: \"aaaa \" ends before the first stop");
    let w = width_for(text, span(text, 6, 10) / 2.0);
    let l = lay(text, w);
    assert_eq!(l.lines.len(), 2, "{:?}", lines(&l));
    assert_eq!(l.lines[1].start, 5, "the tab starts the second line: {:?}", lines(&l));
    let b = l.lines[1].edges[1].0 - l.inner.x0;
    assert!((b - 72.0).abs() < 0.01, "\"bbbb\" at the first stop of line 2, got {b}");
}

#[test]
fn a_tab_glued_to_a_word_after_several_words_wraps_with_it() {
    // Same rule further into a paragraph: "x yy \tzzzz" -> line 1 "x yy", line 2 "\tzzzz".
    let text = "x yy \tzzzz";
    assert!(span(text, 0, 5) < 72.0, "test premise");
    let w = width_for(text, span(text, 6, 10) / 3.0);
    let l = lay(text, w);
    assert_eq!(l.lines.len(), 2, "{:?}", lines(&l));
    assert_eq!(l.lines[1].start, 5, "{:?}", lines(&l));
    assert!(l.lines[0].end <= 5, "the spaces before the tab stay on line 1: {:?}", lines(&l));
    assert!((l.lines[1].edges[1].0 - l.inner.x0 - 72.0).abs() < 0.01);
}

#[test]
fn a_tab_followed_by_spaces_stays_and_only_the_word_wraps() {
    // "aaaa \t  bbbb": the tab fits, the spaces hang, "bbbb" starts line 2 at the margin.
    let text = "aaaa \t  bbbb";
    let w = width_for(text, span(text, 6, 12) / 2.0);
    let l = lay(text, w);
    assert_eq!(l.lines.len(), 2, "{:?}", lines(&l));
    assert_eq!(l.lines[1].start, 8, "{:?}", lines(&l));
    assert!((l.lines[1].edges[0].0 - l.inner.x0).abs() < 0.01, "\"bbbb\" at the left edge");
}

#[test]
fn a_tab_that_fits_with_its_word_stays_on_the_line() {
    // Room for the tab and the word: one line, word at the stop.
    let text = "aaaa \tbbbb";
    let w = width_for(text, span(text, 6, 10) + 5.0);
    let l = lay(text, w);
    assert_eq!(l.lines.len(), 1, "{:?}", lines(&l));
    assert!((l.lines[0].edges[6].0 - l.inner.x0 - 72.0).abs() < 0.01);
}

#[test]
fn tab_runs_wrap_at_the_tab_that_passes_the_edge() {
    // "aa \t \tbbbb" with room for "bbbb" after the first stop but not a second stop: the first
    // tab (to 72) fits, the space hangs; the second tab (to 144) does not fit, so it starts line 2
    // and "bbbb" sits at that line's first stop (72).
    let text = "aa \t \tbbbb";
    let w = width_for(text, span(text, 6, 10) + 5.0);
    assert!(span(text, 6, 10) + 5.0 < 72.0, "test premise: the second stop is past the edge");
    let l = lay(text, w);
    assert_eq!(l.lines.len(), 2, "{:?}", lines(&l));
    assert_eq!(l.lines[1].start, 5, "{:?}", lines(&l));
    assert!((l.lines[1].edges[1].0 - l.inner.x0 - 72.0).abs() < 0.01);
}
