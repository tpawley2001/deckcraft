//! A line a few hundredths of a point wider than its box stays on one line, as PowerPoint draws it.
//! Measured from PowerPoint's PDF export of a legacy deck: "2003" in 9 pt bold Arial (4 x 1139/2048 em
//! = 20.0215 pt) in a 20.0 pt wide, zero-inset, wrapping, centred text box is drawn on ONE line
//! starting at the box's left edge (+0.1 pt). Font-independent: widths are measured with our own layout.

use super::{Ctx, NoFields, Opts, Rect, Shape, TextBody, TextLayout, layout};
use deckcraft_model::defaults;
use deckcraft_model::text::BodyProps;
use deckcraft_model::{LayoutType, Presentation, Xfrm};

const OVERFLOW_PT: f64 = 20.021484375 - 20.0;

fn setup(text: &str, w: f64) -> (Presentation, Shape) {
    let mut p = Presentation::default();
    let lay = defaults::layout_of_kind(&p, LayoutType::TitleAndContent).unwrap();
    let mut s = defaults::new_slide(&mut p, lay).expect("slide");
    let mut sh = s.shapes.remove(1);
    sh.xfrm = Some(Xfrm::new(0.0, 0.0, w, 100.0));
    let mut tb = TextBody::from_text(text);
    tb.body = BodyProps {
        inset_l: Some(0.0),
        inset_t: Some(0.0),
        inset_r: Some(0.0),
        inset_b: Some(0.0),
        wrap: Some(true),
        ..tb.body.clone()
    };
    for para in &mut tb.paragraphs {
        para.props.align = Some(deckcraft_model::text::Align::Center);
        para.props.indent = Some(0.0);
        para.props.margin_left = Some(0.0);
        for r in &mut para.runs {
            r.props.size = Some(9.0);
            r.props.bold = Some(true);
            r.props.font = Some("Arial".into());
        }
    }
    sh.text = Some(tb);
    s.shapes = vec![sh.clone()];
    p.slides = vec![std::sync::Arc::new(s)];
    (p, sh)
}

fn lay(text: &str, w: f64) -> TextLayout {
    let (p, sh) = setup(text, w);
    let ctx = Ctx::for_slide(&p, &p.slides[0]).unwrap();
    let opts = Opts { rect: Rect::new(0.0, 0.0, w, 100.0), fields: &NoFields, prompt_color: None, no_shrink: false };
    layout(&ctx, &sh, sh.text.as_ref().unwrap(), &opts)
}

/// Single-line width of `text` laid out in a box far wider than it.
fn natural_width(text: &str) -> f64 {
    let l = lay(text, 500.0);
    assert_eq!(l.lines.len(), 1, "{text:?} must fit 500 pt");
    l.content_width
}

fn first_glyph_x(l: &TextLayout) -> f64 {
    l.runs.iter().flat_map(|r| r.glyphs.iter().map(|g| g.1)).fold(f64::INFINITY, f64::min)
}

#[test]
fn fit_slack_hair_overflow_stays_on_one_line() {
    let w = natural_width("2003");
    let l = lay("2003", w - OVERFLOW_PT);
    assert_eq!(l.lines.len(), 1, "\"2003\" {OVERFLOW_PT} pt wider than its line must stay on one line");
    let x = first_glyph_x(&l);
    assert!((x - l.inner.x0).abs() <= 0.25, "first glyph at {x}, box left {}: PowerPoint starts at the left edge", l.inner.x0);
}

#[test]
fn fit_slack_real_overflow_still_breaks() {
    let w = natural_width("2003");
    let l = lay("2003", w - 2.5);
    assert!(l.lines.len() >= 2, "half a digit too wide must still wrap, got {} line(s)", l.lines.len());
}

#[test]
fn fit_slack_breaks_at_the_space() {
    let w = natural_width("2003");
    let l = lay("2003 2003", w + 1.0);
    assert_eq!(l.lines.len(), 2, "two words, room for one: two lines");
}
