//! Rotated text keeps `a:bodyPr` insets on the shape's own sides (ECMA-376 §21.1.2.1.1), as PowerPoint
//! draws it: with `vert` the line runs along the shape's height, so `tIns`/`bIns` shorten the line and
//! `lIns`/`rIns` sit across it. `TextLayout::inner` is in the turned layout space (a box with the shape's
//! width and height swapped, centred on the shape).
use super::{Ctx, NoFields, Opts, Rect, Shape, TextLayout, layout};
use deckcraft_model::defaults;
use deckcraft_model::text::{TextBody, TextDir};
use deckcraft_model::{LayoutType, Presentation, Xfrm};

const W: f64 = 40.0;
const H: f64 = 200.0;

fn setup(vert: Option<TextDir>) -> (Presentation, Shape) {
    let mut p = Presentation::default();
    let lay = defaults::layout_of_kind(&p, LayoutType::TitleAndContent).unwrap();
    let mut s = defaults::new_slide(&mut p, lay).expect("slide");
    let mut body = s.shapes.remove(1);
    body.xfrm = Some(Xfrm::new(0.0, 0.0, W, H));
    let mut t = TextBody::from_text("Axis label");
    t.body.vert = vert;
    t.body.autofit = None;
    t.body.wrap = Some(true);
    // Physical insets: left 10, top 5, right 2, bottom 1 (points).
    (t.body.inset_l, t.body.inset_t, t.body.inset_r, t.body.inset_b) = (Some(10.0), Some(5.0), Some(2.0), Some(1.0));
    body.text = Some(t);
    s.shapes = vec![body.clone()];
    p.slides = vec![std::sync::Arc::new(s)];
    (p, body)
}

fn lay(vert: Option<TextDir>) -> TextLayout {
    let (p, sh) = setup(vert);
    let ctx = Ctx::for_slide(&p, &p.slides[0]).unwrap();
    layout(&ctx, &sh, sh.text.as_ref().unwrap(), &Opts { rect: Rect::new(0.0, 0.0, W, H), fields: &NoFields, prompt_color: None, no_shrink: false })
}

fn near(r: Rect, e: (f64, f64, f64, f64)) -> bool {
    (r.x0 - e.0).abs() < 0.01 && (r.y0 - e.1).abs() < 0.01 && (r.x1 - e.2).abs() < 0.01 && (r.y1 - e.3).abs() < 0.01
}

#[test]
fn horizontal_text_insets_are_unchanged() {
    let l = lay(None);
    assert!(near(l.inner, (10.0, 5.0, 38.0, 199.0)), "{:?}", l.inner);
}

#[test]
fn vert_text_line_is_shortened_by_top_and_bottom_insets() {
    // Turned box (-80, 80)-(120, 120). Rotation 90: line start = shape top (tIns 5), line end = shape
    // bottom (bIns 1), first-line side = shape right (rIns 2), last-line side = shape left (lIns 10).
    let l = lay(Some(TextDir::Vertical));
    assert_eq!(l.rotation, 90.0);
    assert!((l.inner.width() - 194.0).abs() < 0.01, "line length = height - tIns - bIns: {:?}", l.inner);
    assert!((l.inner.height() - 28.0).abs() < 0.01, "across = width - lIns - rIns: {:?}", l.inner);
    assert!(near(l.inner, (-75.0, 82.0, 119.0, 110.0)), "{:?}", l.inner);
}

#[test]
fn ea_vert_text_maps_insets_like_vert() {
    let l = lay(Some(TextDir::EaVertical));
    assert!(near(l.inner, (-75.0, 82.0, 119.0, 110.0)), "{:?}", l.inner);
}

#[test]
fn vert270_text_maps_insets_the_other_way() {
    // Rotation 270: line start = shape bottom (bIns 1), line end = shape top (tIns 5), first-line side =
    // shape left (lIns 10), last-line side = shape right (rIns 2).
    let l = lay(Some(TextDir::Vertical270));
    assert_eq!(l.rotation, 270.0);
    assert!(near(l.inner, (-79.0, 90.0, 115.0, 118.0)), "{:?}", l.inner);
}
