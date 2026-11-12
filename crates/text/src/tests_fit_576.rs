//! PowerPoint decides whether a line fits from glyph advances each rounded to its 1/576-inch layout
//! unit (1/8 pt). Measured from PowerPoint's PDF export of a legacy deck: "Interns are useful computer
//! savvy individuals." in 30 pt Arial (exact advances sum to 606.958 pt; each rounded to 1/8 pt they sum
//! to 606.125 pt) stays on ONE line in a 606.6 pt wide line; a 29 pt bold title (705.700 exact, 705.500 rounded)
//! stays on one line in 705.6 pt. Font-independent: the widths come from the face our layout picked.

use super::{Ctx, NoFields, Opts, Rect, Shape, TextBody, TextLayout, layout};
use deckcraft_model::defaults;
use deckcraft_model::text::BodyProps;
use deckcraft_model::{LayoutType, Presentation, Xfrm};

const TEXT: &str = "Interns are useful computer savvy individuals.";
const SIZE: f64 = 30.0;
const SLACK: f64 = 1.0 / 16.0;

fn setup(w: f64) -> (Presentation, Shape) {
    let mut p = Presentation::default();
    let lay = defaults::layout_of_kind(&p, LayoutType::TitleAndContent).unwrap();
    let mut s = defaults::new_slide(&mut p, lay).expect("slide");
    let mut sh = s.shapes.remove(1);
    sh.xfrm = Some(Xfrm::new(0.0, 0.0, w, 200.0));
    let mut tb = TextBody::from_text(TEXT);
    tb.body = BodyProps {
        inset_l: Some(0.0),
        inset_t: Some(0.0),
        inset_r: Some(0.0),
        inset_b: Some(0.0),
        wrap: Some(true),
        ..tb.body.clone()
    };
    for para in &mut tb.paragraphs {
        para.props.align = Some(deckcraft_model::text::Align::Left);
        para.props.indent = Some(0.0);
        para.props.margin_left = Some(0.0);
        para.props.bullet = Some(deckcraft_model::text::Bullet::None);
        for r in &mut para.runs {
            r.props.size = Some(SIZE);
            r.props.bold = Some(false);
            r.props.italic = Some(false);
            r.props.font = Some("Arial".into());
        }
    }
    sh.text = Some(tb);
    s.shapes = vec![sh.clone()];
    p.slides = vec![std::sync::Arc::new(s)];
    (p, sh)
}

fn lay(w: f64) -> TextLayout {
    let (p, sh) = setup(w);
    let ctx = Ctx::for_slide(&p, &p.slides[0]).unwrap();
    let opts = Opts { rect: Rect::new(0.0, 0.0, w, 200.0), fields: &NoFields, prompt_color: None, no_shrink: false };
    layout(&ctx, &sh, sh.text.as_ref().unwrap(), &opts)
}

/// (exact, rounded): the sum of TEXT's advances at SIZE in the face the layout chose, and the same sum
/// with each advance rounded to the nearest 1/8 pt.
fn widths() -> (f64, f64) {
    let l = lay(800.0);
    assert_eq!(l.lines.len(), 1);
    let face = &l.runs.first().expect("a run").face;
    let adv: Vec<f64> = TEXT.chars().map(|c| face.advance(face.glyph_for(c)) * SIZE / face.upem).collect();
    let exact: f64 = adv.iter().sum();
    let rounded: f64 = adv.iter().map(|a| (a * 8.0).round() / 8.0).sum();
    assert!((l.content_width - exact).abs() <= 0.01, "unkerned layout width {} vs advance sum {exact}", l.content_width);
    assert!(exact - rounded >= 0.15, "this face's rounding gap {} is too small to tell the rules apart", exact - rounded);
    (exact, rounded)
}

#[test]
fn rounded_advances_fit_keeps_one_line() {
    let (exact, rounded) = widths();
    let w = rounded + 0.01;
    assert!(exact > w + SLACK);
    let l = lay(w);
    assert_eq!(l.lines.len(), 1, "rounded advances {rounded} pt fit {w} pt: PowerPoint keeps the line whole (exact {exact})");
}

#[test]
fn rounded_advances_still_wrap_when_over() {
    let (_, rounded) = widths();
    let w = rounded - 0.2;
    let l = lay(w);
    assert!(l.lines.len() >= 2, "rounded {rounded} pt > {w} pt + 1/16: must wrap, got {} line(s)", l.lines.len());
}

#[test]
fn drawn_width_stays_exact() {
    let (exact, rounded) = widths();
    let l = lay(rounded + 0.01);
    assert!((l.content_width - exact).abs() <= 0.01, "drawn width {} must stay the exact {exact}", l.content_width);
}
