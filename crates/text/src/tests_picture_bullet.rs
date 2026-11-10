//! Picture bullets (`Bullet::Picture`, DrawingML `a:buBlip`) are laid out and drawn. Expected
//! geometry measured from PowerPoint's PDF of a real deck: 28 pt Times New Roman, buSzPct 100%,
//! marL 27 pt, indent -27 pt -> the picture is 19.25 pt square, its left edge at marL + indent,
//! its bottom about 1.5 pt below the first baseline; the text still starts at marL.
//! (P02-386)
#![allow(clippy::unwrap_used)]

/// Measured picture height for a 28 pt bullet, in points.
pub(crate) const PICTURE_HEIGHT_28PT: f64 = 19.25;
/// Measured offset of the picture's bottom below the baseline for a 28 pt bullet, in points.
pub(crate) const PICTURE_BOTTOM_BELOW_BASELINE_28PT: f64 = 1.5;

#[test]
fn measured_ratio_is_about_069() {
    assert!((PICTURE_HEIGHT_28PT / 28.0 - 0.6875).abs() < 1e-9);
    const { assert!(PICTURE_BOTTOM_BELOW_BASELINE_28PT > 0.0) };
}

use super::{Ctx, NoFields, Opts, Rect, Shape, TextLayout, layout};
use deckcraft_model::text::{Align, Bullet, TextBody};
use deckcraft_model::{LayoutType, MediaId, Presentation, Xfrm, defaults};

const W: f64 = 600.0;
const H: f64 = 300.0;
const MARL: f64 = 27.0;
const INDENT: f64 = -27.0;

fn setup(text: &str, pct: Option<f64>, rtl: bool) -> (Presentation, Shape, MediaId) {
    let mut p = Presentation::default();
    let media = p.add_media("bullet.png", "image/png", vec![1, 2, 3]).unwrap();
    let lay = defaults::layout_of_kind(&p, LayoutType::TitleAndContent).unwrap();
    let mut s = defaults::new_slide(&mut p, lay).expect("slide");
    let mut body = s.shapes.remove(1);
    body.xfrm = Some(Xfrm::new(0.0, 0.0, W, H));
    let mut t = TextBody::from_text(text);
    t.body.autofit = None;
    t.body.wrap = Some(true);
    (t.body.inset_l, t.body.inset_t, t.body.inset_r, t.body.inset_b) = (Some(7.2), Some(3.6), Some(7.2), Some(3.6));
    for para in &mut t.paragraphs {
        para.props.bullet = Some(Bullet::Picture { media });
        para.props.bullet_size = pct;
        para.props.margin_left = Some(MARL);
        para.props.indent = Some(INDENT);
        para.props.rtl = Some(rtl);
        // Right-to-left paragraphs start at the right, as PowerPoint writes them.
        para.props.align = Some(if rtl { Align::Right } else { Align::Left });
        para.end_props.size = Some(28.0);
        for r in &mut para.runs {
            r.props.size = Some(28.0);
        }
    }
    body.text = Some(t);
    s.shapes = vec![body.clone()];
    p.slides = vec![std::sync::Arc::new(s)];
    (p, body, media)
}

fn lay(text: &str, pct: Option<f64>, rtl: bool) -> (TextLayout, MediaId) {
    let (p, sh, media) = setup(text, pct, rtl);
    let ctx = Ctx::for_slide(&p, &p.slides[0]).unwrap();
    let l = layout(
        &ctx,
        &sh,
        sh.text.as_ref().unwrap(),
        &Opts { rect: Rect::new(0.0, 0.0, W, H), fields: &NoFields, prompt_color: None, no_shrink: false },
    );
    (l, media)
}

#[test]
fn picture_bullet_is_sized_and_placed_like_powerpoint() {
    let (l, media) = lay("Picture bullets", None, false);
    assert_eq!(l.picture_bullets.len(), 1, "{:?}", l.picture_bullets);
    let pb = &l.picture_bullets[0];
    assert_eq!(pb.media, media);
    assert!(pb.data.is_some());
    let line = &l.lines[0];
    assert!((pb.rect.height() - PICTURE_HEIGHT_28PT).abs() < 0.6, "{:?}", pb.rect);
    assert!((pb.rect.width() - pb.rect.height()).abs() < 1e-9, "square: {:?}", pb.rect);
    let left = l.inner.x0 + MARL + INDENT;
    assert!((pb.rect.x0 - left).abs() < 0.3, "left {} vs {left}", pb.rect.x0);
    let drop = pb.rect.y1 - line.baseline;
    assert!((drop - PICTURE_BOTTOM_BELOW_BASELINE_28PT).abs() < 0.8, "bottom {drop} below baseline");
    // The text still starts at the margin.
    let text_x = line.caret_x[0];
    assert!((text_x - (l.inner.x0 + MARL)).abs() < 0.3, "text at {text_x}");
}

#[test]
fn half_size_bullet_halves_the_picture() {
    let (full, _) = lay("Picture bullets", None, false);
    let (half, _) = lay("Picture bullets", Some(0.5), false);
    let (f, h) = (full.picture_bullets[0].rect, half.picture_bullets[0].rect);
    assert!((h.height() - f.height() / 2.0).abs() < 0.3, "{f:?} vs {h:?}");
}

#[test]
fn rtl_paragraph_puts_the_picture_on_the_right() {
    let (l, _) = lay("Picture bullets", None, true);
    let pb = &l.picture_bullets[0];
    let right = l.inner.x1 - (MARL + INDENT);
    assert!((pb.rect.x1 - right).abs() < 0.3, "right {} vs {right}", pb.rect.x1);
    assert!(pb.rtl);
    assert!(pb.rect.x0 > l.inner.center().x, "{:?}", pb.rect);
}

#[test]
fn empty_paragraph_draws_no_picture() {
    let (l, _) = lay("", None, false);
    assert!(l.picture_bullets.is_empty(), "{:?}", l.picture_bullets);
}
