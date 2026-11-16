//! A single-spaced line whose runs use different fonts is as tall as a single-font line: PowerPoint
//! spaces it 1.2 x its largest size, whatever the fonts. Measured on PowerPoint's PDF export: 16 pt
//! Arial lines with Courier New runs keep the 19.2 pt pitch of plain 16 pt Arial lines (three lines
//! 57.7 pt apart, 3 x 19.2 = 57.6), where adding Arial's ascent to Courier New's (deeper) descent
//! makes each such line about 1.4 pt taller.
//!
//! Each case lays out three paragraphs (plain Arial, the line under test, plain Arial) and compares
//! the first-to-last baseline gap with the same three paragraphs where the middle one is plain Arial.

use deckcraft_geom::Rect;
use deckcraft_model::defaults;
use deckcraft_model::resolve::Ctx;
use deckcraft_model::text::{Bullet, Paragraph, Run, RunProps, TextBody};
use deckcraft_model::{LayoutType, Presentation, Xfrm};
use deckcraft_text::{NoFields, Opts, layout};

fn props(font: &str, size: f64) -> RunProps {
    RunProps { font: Some(font.into()), size: Some(size), ..Default::default() }
}

fn para(runs: &[(&str, &str, f64)]) -> Paragraph {
    let mut p = Paragraph::new("");
    p.runs = runs.iter().map(|(t, f, s)| Run::with(*t, props(f, *s))).collect();
    p.props.bullet = Some(Bullet::None);
    p.props.space_before = None;
    p.props.space_after = None;
    p
}

/// Baseline gap (pt) from the first to the third paragraph.
fn gap(outer: f64, middle: &[(&str, &str, f64)]) -> f64 {
    let mut p = Presentation::default();
    let lay = defaults::layout_of_kind(&p, LayoutType::TitleAndContent).expect("layout");
    let mut s = defaults::new_slide(&mut p, lay).expect("slide");
    let mut body = s.shapes.remove(1);
    body.xfrm = Some(Xfrm::new(0.0, 0.0, 800.0, 400.0));
    let plain = [("Plain line of text", "Arial", outer)];
    body.text = Some(TextBody { paragraphs: vec![para(&plain), para(middle), para(&plain)], ..Default::default() });
    s.shapes = vec![body.clone()];
    p.slides = vec![std::sync::Arc::new(s)];
    let ctx = Ctx::for_slide(&p, &p.slides[0]).expect("ctx");
    let opts = Opts { rect: Rect::new(0.0, 0.0, 800.0, 400.0), fields: &NoFields, prompt_color: None, no_shrink: true };
    let out = layout(&ctx, &body, body.text.as_ref().expect("text"), &opts);
    let first = out.lines.iter().find(|l| l.para == 0).expect("first line").baseline;
    let last = out.lines.iter().find(|l| l.para == 2).expect("last line").baseline;
    last - first
}

fn assert_same(case: &str, outer: f64, middle: &[(&str, &str, f64)], reference: &[(&str, &str, f64)]) {
    let got = gap(outer, middle);
    let want = gap(outer, reference);
    assert!((got - want).abs() <= 0.05, "{case}: baseline gap {got:.2} pt, a single-font line gives {want:.2} pt");
}

#[test]
fn arial_with_courier_new_run_keeps_the_arial_pitch() {
    assert_same(
        "16 pt Arial + Courier New",
        16.0,
        &[("Object dereference: i.e. ", "Arial", 16.0), ("(*ptr).f()", "Courier New", 16.0)],
        &[("Object dereference: i.e. (*ptr).f()", "Arial", 16.0)],
    );
}

#[test]
fn alternating_arial_and_courier_new_runs_keep_the_pitch() {
    assert_same(
        "14 pt alternating runs",
        14.0,
        &[
            ("Implicit conversions: ", "Arial", 14.0),
            ("C*", "Courier New", 14.0),
            (" to ", "Arial", 14.0),
            ("A*", "Courier New", 14.0),
            (", and ", "Arial", 14.0),
            ("const A*", "Courier New", 14.0),
        ],
        &[("Implicit conversions: C* to A*, and const A*", "Arial", 14.0)],
    );
}

#[test]
fn courier_new_alone_keeps_the_pitch() {
    assert_same("16 pt Courier New only", 16.0, &[("int rand(void)", "Courier New", 16.0)], &[("int rand(void)", "Arial", 16.0)]);
}

#[test]
fn times_with_arial_keeps_the_pitch() {
    assert_same(
        "20 pt Times New Roman + Arial",
        20.0,
        &[("Serif words ", "Times New Roman", 20.0), ("and sans words", "Arial", 20.0)],
        &[("Serif words and sans words", "Arial", 20.0)],
    );
}

#[test]
fn larger_arial_with_smaller_courier_new_is_the_larger_size_pitch() {
    assert_same(
        "24 pt Arial + 16 pt Courier New",
        24.0,
        &[("Call ", "Arial", 24.0), ("rcp_dynamic_cast<T>(p)", "Courier New", 16.0)],
        &[("Call it now", "Arial", 24.0)],
    );
}
