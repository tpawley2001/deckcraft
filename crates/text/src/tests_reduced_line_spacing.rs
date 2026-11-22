//! Line spacing under 100 % takes the whole reduction off the space above the baseline: the
//! descent stays full size. Measured from PowerPoint's PDF export of a legacy deck (14 lines of
//! 28 pt Arial at 80 %): the first baseline sits 20.54 pt below the text top, which is
//! `lh - desc` (26.88 - 33.6 x 0.19), not `asc x 0.8` (21.78). The pitch is unchanged.
//! Single and exact (`spcPts`) spacing keep their placement; above 100 % see tests_line_spacing_over_100.rs.
//! Font-independent: the ascent share comes from laying out the same text at 100 %.

use super::{Ctx, NoFields, Opts, Rect, Shape, TextBody, TextLayout, layout};
use deckcraft_model::defaults;
use deckcraft_model::text::{BodyProps, Bullet, Spacing};
use deckcraft_model::{LayoutType, Presentation, Xfrm};

fn setup(text: &str, size: f64, spacing: Option<Spacing>) -> (Presentation, Shape) {
    let mut p = Presentation::default();
    let lay = defaults::layout_of_kind(&p, LayoutType::TitleAndContent).unwrap();
    let mut s = defaults::new_slide(&mut p, lay).expect("slide");
    let mut sh = s.shapes.remove(1);
    sh.xfrm = Some(Xfrm::new(0.0, 0.0, 600.0, 500.0));
    let mut tb = TextBody::from_text(text);
    tb.body = BodyProps {
        inset_l: Some(7.2),
        inset_t: Some(3.6),
        inset_r: Some(7.2),
        inset_b: Some(3.6),
        wrap: Some(true),
        anchor: Some(deckcraft_model::text::Anchor::Top),
        ..tb.body.clone()
    };
    for para in &mut tb.paragraphs {
        para.props.indent = Some(0.0);
        para.props.margin_left = Some(0.0);
        para.props.bullet = Some(Bullet::None);
        para.props.line_spacing = spacing;
        para.props.space_before = Some(Spacing::Pts(0.0));
        para.props.space_after = Some(Spacing::Pts(0.0));
        for r in &mut para.runs {
            r.props.size = Some(size);
            r.props.font = Some("Arial".into());
            r.props.bold = Some(false);
        }
    }
    sh.text = Some(tb);
    s.shapes = vec![sh.clone()];
    p.slides = vec![std::sync::Arc::new(s)];
    (p, sh)
}

fn lay(text: &str, size: f64, spacing: Option<Spacing>) -> TextLayout {
    let (p, sh) = setup(text, size, spacing);
    let ctx = Ctx::for_slide(&p, &p.slides[0]).unwrap();
    let opts = Opts { rect: Rect::new(0.0, 0.0, 600.0, 500.0), fields: &NoFields, prompt_color: None, no_shrink: false };
    layout(&ctx, &sh, sh.text.as_ref().unwrap(), &opts)
}

/// (first baseline - top, top of the first line, pitch between the first two lines if any).
fn first(l: &TextLayout) -> (f64, f64, Option<f64>) {
    let a = &l.lines[0];
    let pitch = l.lines.get(1).map(|b| b.top - a.top);
    (a.baseline - a.top, a.top, pitch)
}

/// The face's ascent share `s` and natural line height at `size`, from single spacing.
fn single(size: f64) -> (f64, f64) {
    let l = lay("Line one\nLine two", size, Some(Spacing::Pct(1.0)));
    let (asc, _, pitch) = first(&l);
    let natural = pitch.unwrap();
    (asc / natural, natural)
}

fn close(got: f64, want: f64, tol: f64, what: &str) {
    assert!((got - want).abs() <= tol, "{what}: got {got:.3}, want {want:.3}");
}

#[test]
fn eighty_percent_keeps_the_full_descent() {
    let (s, natural) = single(28.0);
    close(natural, 33.6, 0.01, "natural line height of 28 pt");
    let l = lay("Line one\nLine two", 28.0, Some(Spacing::Pct(0.8)));
    let (b, top, pitch) = first(&l);
    close(top, 3.6, 1e-6, "text top");
    close(pitch.unwrap(), 26.88, 0.01, "pitch at 80 %");
    close(b, 26.88 - 33.6 * (1.0 - s), 1e-6, "first baseline at 80 %");
    // Liberation Sans / Arial: s = 0.8103, so 20.51 (PowerPoint: 20.54).
    close(b, 20.51, 0.05, "first baseline at 80 % (Arial metrics)");
    // The second line sits one pitch below.
    close(l.lines[1].baseline - l.lines[0].baseline, 26.88, 0.01, "second baseline");
}

#[test]
fn single_spacing_is_unchanged() {
    let (s, _) = single(28.0);
    let l = lay("Line one\nLine two", 28.0, Some(Spacing::Pct(1.0)));
    let (b, _, pitch) = first(&l);
    close(pitch.unwrap(), 33.6, 0.01, "pitch at 100 %");
    close(b, 33.6 * s, 1e-6, "first baseline at 100 %");
    close(b, 27.23, 0.05, "first baseline at 100 % (Arial metrics)");
}

#[test]
fn ninety_percent_at_eighteen_points() {
    let (s, natural) = single(18.0);
    close(natural, 21.6, 0.01, "natural line height of 18 pt");
    let l = lay("Line one\nLine two", 18.0, Some(Spacing::Pct(0.9)));
    let (b, _, pitch) = first(&l);
    close(pitch.unwrap(), 19.44, 0.01, "pitch at 90 %");
    close(b, 19.44 - 21.6 * (1.0 - s), 1e-6, "first baseline at 90 %");
    close(b, 15.34, 0.05, "first baseline at 90 % (Arial metrics)");
}

#[test]
fn spacing_above_single_keeps_its_pitch() {
    // Above 100 % the baseline sits at 75 % of the pitch (tests_line_spacing_over_100.rs).
    let l = lay("Line one\nLine two", 28.0, Some(Spacing::Pct(1.2)));
    let (b, _, pitch) = first(&l);
    close(pitch.unwrap(), 40.32, 0.01, "pitch at 120 %");
    close(b, 40.32 * 0.75, 0.05, "first baseline at 120 %");
}

#[test]
fn exact_spacing_is_unchanged() {
    let l = lay("Line one\nLine two", 28.0, Some(Spacing::Pts(20.0)));
    let (b, _, pitch) = first(&l);
    close(pitch.unwrap(), 20.0, 1e-6, "exact pitch");
    close(b, 16.0, 1e-6, "exact baseline at 80 % of the pitch");
}

#[test]
fn a_tiny_factor_never_lifts_the_baseline_above_the_line_top() {
    let l = lay("Line one\nLine two", 28.0, Some(Spacing::Pct(0.1)));
    let (b, _, _) = first(&l);
    assert!(b >= 0.0, "baseline above the line top: {b}");
}
