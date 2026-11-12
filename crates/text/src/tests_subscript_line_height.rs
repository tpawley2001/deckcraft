//! A line whose text is all subscript (or superscript) is as tall as the smaller size the text is
//! drawn at, and its underline follows the shifted glyphs. Measured from PowerPoint's PDF export of a
//! legacy deck: paragraphs of 24 pt Arial with baseline -25 % draw at 16 pt (2/3), one line every
//! 19.2 pt (1.2 x 16, as plain 16 pt text), the baseline 6.0 pt (25 % of 24 pt) below where plain
//! 16 pt text sits, and underlined words are underlined just below the drawn glyphs.
//! Font-independent: expected values come from laying out plain 16 pt text in the same box.

use super::{Ctx, NoFields, Opts, Rect, Shape, TextBody, TextLayout, layout};
use deckcraft_model::defaults;
use deckcraft_model::text::{BodyProps, Bullet};
use deckcraft_model::{LayoutType, Presentation, Xfrm};

const TEXT: &str = "Remote likelihood\nRemote likelihood\nRemote likelihood";

/// Each paragraph gets runs (size, baseline offset) in order, each run "Remote likelihood" split in two.
fn setup(runs: &[(f64, Option<f64>)]) -> (Presentation, Shape) {
    let mut p = Presentation::default();
    let lay = defaults::layout_of_kind(&p, LayoutType::TitleAndContent).unwrap();
    let mut s = defaults::new_slide(&mut p, lay).expect("slide");
    let mut sh = s.shapes.remove(1);
    sh.xfrm = Some(Xfrm::new(0.0, 0.0, 500.0, 300.0));
    let mut tb = TextBody::from_text(TEXT);
    tb.body = BodyProps {
        inset_l: Some(0.0),
        inset_t: Some(0.0),
        inset_r: Some(0.0),
        inset_b: Some(0.0),
        wrap: Some(true),
        anchor: Some(deckcraft_model::text::Anchor::Top),
        ..tb.body.clone()
    };
    for para in &mut tb.paragraphs {
        para.props.indent = Some(0.0);
        para.props.margin_left = Some(0.0);
        para.props.bullet = Some(Bullet::None);
        para.props.line_spacing = None;
        para.props.space_before = None;
        para.props.space_after = None;
        let base = para.runs[0].clone();
        para.runs = runs
            .iter()
            .enumerate()
            .map(|(i, &(size, baseline))| {
                let mut r = base.clone();
                r.text = if runs.len() == 1 { "Remote likelihood".into() } else if i == 0 { "Remote ".into() } else { "likelihood".into() };
                r.props.size = Some(size);
                r.props.baseline = baseline;
                r.props.underline = Some("sng".into());
                r.props.font = Some("Arial".into());
                r.props.bold = Some(false);
                r
            })
            .collect();
    }
    sh.text = Some(tb);
    s.shapes = vec![sh.clone()];
    p.slides = vec![std::sync::Arc::new(s)];
    (p, sh)
}

fn lay(runs: &[(f64, Option<f64>)]) -> TextLayout {
    let (p, sh) = setup(runs);
    let ctx = Ctx::for_slide(&p, &p.slides[0]).unwrap();
    let opts = Opts { rect: Rect::new(0.0, 0.0, 500.0, 300.0), fields: &NoFields, prompt_color: None, no_shrink: false };
    layout(&ctx, &sh, sh.text.as_ref().unwrap(), &opts)
}

fn pitch(l: &TextLayout) -> f64 {
    assert!(l.lines.len() >= 2, "three paragraphs, got {} line(s)", l.lines.len());
    l.lines[1].top - l.lines[0].top
}

/// The drawn baseline (glyph y) of the first line's first glyph.
fn glyph_baseline(l: &TextLayout) -> f64 {
    l.runs.iter().flat_map(|r| r.glyphs.iter().map(|g| g.2)).fold(f64::INFINITY, f64::min)
}

/// Top of the first underline (the one nearest the top of the box), skipping highlight boxes.
fn first_underline_top(l: &TextLayout) -> f64 {
    l.decos.iter().filter(|d| !d.behind).map(|d| d.rect.y0).fold(f64::INFINITY, f64::min)
}

const SUB: &[(f64, Option<f64>)] = &[(24.0, Some(-0.25))];
const PLAIN16: &[(f64, Option<f64>)] = &[(16.0, None)];
const PLAIN24: &[(f64, Option<f64>)] = &[(24.0, None)];

#[test]
fn all_subscript_lines_are_as_tall_as_the_drawn_size() {
    let (sub, plain) = (pitch(&lay(SUB)), pitch(&lay(PLAIN16)));
    assert!((sub - plain).abs() <= 0.05, "24 pt at -25 % draws at 16 pt: pitch {sub}, plain 16 pt {plain} (PowerPoint 19.2)");
}

#[test]
fn subscript_baseline_drops_a_quarter_of_the_nominal_size() {
    let (sub, plain) = (glyph_baseline(&lay(SUB)), glyph_baseline(&lay(PLAIN16)));
    assert!((sub - (plain + 6.0)).abs() <= 0.1, "glyph baseline {sub}, expected plain 16 pt {plain} + 6.0 (25 % of 24 pt)");
}

#[test]
fn underline_follows_the_shifted_glyphs() {
    let (ls, lp) = (lay(SUB), lay(PLAIN16));
    let sub = first_underline_top(&ls) - glyph_baseline(&ls);
    let plain = first_underline_top(&lp) - glyph_baseline(&lp);
    assert!(sub > 0.0, "the underline must sit below the drawn glyphs' baseline, not through them: {sub}");
    assert!((sub - plain).abs() <= 0.5, "underline {sub} pt below the drawn baseline; plain 16 pt: {plain}");
}

#[test]
fn a_line_mixing_full_size_and_subscript_keeps_the_full_size_pitch() {
    let (mixed, plain) = (pitch(&lay(&[(24.0, None), (24.0, Some(-0.25))])), pitch(&lay(PLAIN24)));
    assert!(mixed + 0.05 >= plain, "a line with plain 24 pt text keeps at least its 24 pt pitch: {mixed} vs {plain}");
}
