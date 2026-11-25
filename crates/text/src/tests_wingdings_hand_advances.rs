//! Wingdings advance widths, in em, for the hand codes (0x42 OK hand, 0x43/0x44 thumbs up/down)
//! and the arrows 0xE9/0xEA, as PowerPoint's PDF export embeds them (the Wingdings `/W` array).
//! A missing Wingdings face draws a Unicode look-alike, but the cell keeps Wingdings' advance.
#![allow(clippy::unwrap_used)]

use super::{Bullet, Ctx, NoFields, Opts, Rect, TextBody, TextLayout, layout, wingdings_advance};
use deckcraft_model::defaults;
use deckcraft_model::text::{Paragraph, Run};
use deckcraft_model::{LayoutType, Presentation, Xfrm};

const MEASURED: &[(u32, f64)] = &[(0x42, 0.793), (0x43, 0.674), (0x44, 0.674), (0xE9, 0.891), (0xEA, 0.891)];

fn s(cp: u32) -> String {
    char::from_u32(cp).unwrap().to_string()
}

#[test]
fn hand_and_arrow_codes_plain_and_private_use() {
    for &(code, adv) in MEASURED {
        assert_eq!(wingdings_advance(Some("Wingdings"), &s(code)), Some(adv), "U+{code:04X}");
        assert_eq!(wingdings_advance(Some("Wingdings"), &s(0xF000 + code)), Some(adv), "U+{:04X}", 0xF000 + code);
    }
}

#[test]
fn guard_other_fonts_untouched() {
    assert_eq!(wingdings_advance(Some("Wingdings 2"), "\u{F043}"), None);
    assert_eq!(wingdings_advance(Some("Webdings"), "\u{F043}"), None);
}

fn lay(text: &str, font: &str, size: f64) -> TextLayout {
    let mut p = Presentation::default();
    let lay = defaults::layout_of_kind(&p, LayoutType::TitleAndContent).unwrap();
    let mut s = defaults::new_slide(&mut p, lay).expect("slide");
    let mut sh = s.shapes.remove(1);
    sh.xfrm = Some(Xfrm::new(0.0, 0.0, 2000.0, 600.0));
    let mut body = TextBody::from_text("x");
    let mut para: Paragraph = body.paragraphs[0].clone();
    let mut r = Run::new(text);
    r.props.size = Some(size);
    r.props.font = Some(font.into());
    para.runs = vec![r];
    para.props.bullet = Some(Bullet::None);
    para.props.margin_left = Some(0.0);
    para.props.indent = Some(0.0);
    body.paragraphs = vec![para];
    sh.text = Some(body);
    s.shapes = vec![sh.clone()];
    p.slides = vec![std::sync::Arc::new(s)];
    let ctx = Ctx::for_slide(&p, &p.slides[0]).unwrap();
    let opts = Opts { rect: Rect::new(0.0, 0.0, 2000.0, 600.0), fields: &NoFields, prompt_color: None, no_shrink: false };
    layout(&ctx, &sh, sh.text.as_ref().unwrap(), &opts)
}

#[test]
fn thumbs_pair_run_is_wingdings_wide() {
    // A 28 pt "thumbs up, thumbs down" pair: PowerPoint advances 2 x 0.674 em = 37.744 pt.
    let l = lay("\u{F043}\u{F044}", "Wingdings", 28.0);
    let c = &l.lines[0].caret_x;
    let width = (c[2] - c[0]).abs();
    assert!((width - 2.0 * 0.674 * 28.0).abs() < 0.05, "pair width {width}");
}
