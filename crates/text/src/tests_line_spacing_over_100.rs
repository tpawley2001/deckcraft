//! Percentage line spacing above 100 %: PowerPoint puts every line's baseline at 75 % of the line's
//! pitch, and the text block ends at the last baseline plus the descent rather than at the bottom of
//! the last full pitch (which moves bottom- and centre-anchored text). Measured from PowerPoint's PDF
//! export of legacy decks: Arial 28 pt at 130 % (pitch 43.68 pt) has its first baseline 32.76 pt below
//! the text top; baseline / (percentage x size) is 0.900 for Arial and Times New Roman at every
//! percentage from 105 % to 160 %. Spacing at or below 100 % and exact spacing keep their placement.
//! Font-independent: the descent comes from laying out the same text at 100 %.

use super::{Ctx, NoFields, Opts, Rect, Shape, TextBody, TextLayout, layout};
use deckcraft_model::defaults;
use deckcraft_model::text::{Anchor, BodyProps, Bullet, Spacing};
use deckcraft_model::{LayoutType, Presentation, Xfrm};

const BOX_H: f64 = 500.0;
const INSET: f64 = 3.6;

fn setup(text: &str, size: f64, spacing: Option<Spacing>, anchor: Anchor) -> (Presentation, Shape) {
    let mut p = Presentation::default();
    let lay = defaults::layout_of_kind(&p, LayoutType::TitleAndContent).unwrap();
    let mut s = defaults::new_slide(&mut p, lay).expect("slide");
    let mut sh = s.shapes.remove(1);
    sh.xfrm = Some(Xfrm::new(0.0, 0.0, 600.0, BOX_H));
    let mut tb = TextBody::from_text(text);
    tb.body = BodyProps {
        inset_l: Some(7.2),
        inset_t: Some(INSET),
        inset_r: Some(7.2),
        inset_b: Some(INSET),
        wrap: Some(true),
        anchor: Some(anchor),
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

fn lay(text: &str, size: f64, spacing: Option<Spacing>, anchor: Anchor) -> TextLayout {
    let (p, sh) = setup(text, size, spacing, anchor);
    let ctx = Ctx::for_slide(&p, &p.slides[0]).unwrap();
    let opts = Opts { rect: Rect::new(0.0, 0.0, 600.0, BOX_H), fields: &NoFields, prompt_color: None, no_shrink: false };
    layout(&ctx, &sh, sh.text.as_ref().unwrap(), &opts)
}

fn close(got: f64, want: f64, tol: f64, what: &str) {
    assert!((got - want).abs() <= tol, "{what}: got {got:.3}, want {want:.3}");
}

const TWO: &str = "Line one\nLine two";
const THREE: &str = "Line one\nLine two\nLine three";

/// (natural pitch, descent) of 28 pt Arial from single spacing, top-anchored.
fn single(size: f64) -> (f64, f64) {
    let l = lay(TWO, size, Some(Spacing::Pct(1.0)), Anchor::Top);
    let (a, b) = (&l.lines[0], &l.lines[1]);
    let natural = b.top - a.top;
    (natural, natural - (a.baseline - a.top))
}

#[test]
fn single_spacing_is_unchanged() {
    let (natural, desc) = single(28.0);
    close(natural, 33.6, 0.01, "natural pitch of 28 pt");
    assert!(desc > 3.0 && desc < 10.0, "descent of 28 pt Arial should be a few points, got {desc:.3}");
}

#[test]
fn baseline_sits_at_three_quarters_of_the_pitch_at_130_percent() {
    let l = lay(TWO, 28.0, Some(Spacing::Pct(1.3)), Anchor::Top);
    let a = &l.lines[0];
    close(a.top, INSET, 1e-6, "text top");
    // 1.3 x 33.6 = 43.68; 0.75 x 43.68 = 32.76 (PowerPoint's PDF: 32.76).
    close(a.baseline - a.top, 32.76, 0.05, "first baseline below the text top at 130 %");
    let b = &l.lines[1];
    close(b.top - a.top, 43.68, 0.05, "pitch at 130 %");
    close(b.baseline - b.top, 32.76, 0.05, "second line's baseline at 75 % of its pitch");
}

#[test]
fn baseline_sits_at_three_quarters_of_the_pitch_at_110_and_150_percent() {
    // 24 pt at 110 %: pitch 31.68, baseline 23.76. 28 pt at 150 %: pitch 50.4, baseline 37.8.
    for (size, pct, pitch, base) in [(24.0, 1.1, 31.68, 23.76), (28.0, 1.5, 50.4, 37.8)] {
        let l = lay(TWO, size, Some(Spacing::Pct(pct)), Anchor::Top);
        let (a, b) = (&l.lines[0], &l.lines[1]);
        close(b.top - a.top, pitch, 0.05, &format!("pitch of {size} pt at {pct}"));
        close(a.baseline - a.top, base, 0.05, &format!("first baseline of {size} pt at {pct}"));
    }
}

#[test]
fn bottom_anchored_text_ends_at_the_last_baseline_plus_descent() {
    let (_, desc) = single(28.0);
    let l = lay(THREE, 28.0, Some(Spacing::Pct(1.25)), Anchor::Bottom);
    let last = l.lines.last().unwrap();
    close(last.baseline + desc, BOX_H - INSET, 0.05, "bottom-anchored text: last baseline + descent at the inner bottom");
    let first = &l.lines[0];
    // Three lines of 42 pt: the block is 2 x 42 + 0.75 x 42 + descent tall.
    close(BOX_H - INSET - first.top, 2.0 * 42.0 + 31.5 + desc, 0.05, "bottom-anchored block height");
}

#[test]
fn centre_anchored_block_is_centred_on_its_visible_extent() {
    let (_, desc) = single(28.0);
    let l = lay(THREE, 28.0, Some(Spacing::Pct(1.25)), Anchor::Middle);
    let (first, last) = (&l.lines[0], l.lines.last().unwrap());
    let mid = (first.top + last.baseline + desc) / 2.0;
    close(mid, BOX_H / 2.0, 0.05, "centre of [first line top, last baseline + descent]");
}

#[test]
fn bottom_anchored_single_spacing_is_unchanged() {
    // At 100 % the block still ends at the bottom of the last full pitch.
    let (natural, _) = single(28.0);
    let l = lay(THREE, 28.0, Some(Spacing::Pct(1.0)), Anchor::Bottom);
    let last = l.lines.last().unwrap();
    close(last.top + natural, BOX_H - INSET, 0.05, "bottom-anchored single spacing");
}
