//! Text in a .ppt shape that is not a placeholder (a text box, textType 4 "Other") and stores no
//! typeface, size or alignment of its own takes them from the DOCUMENT's text style for Other text
//! (the `TextMasterStyleAtom` with recInstance 4 in the `DocumentContainer`'s `EnvironmentContainer`,
//! [MS-PPT] 2.4.2 / 2.9.35), not from the main master's `TextMasterStyleAtom` instance 4.
//!
//! Measured in PowerPoint's rendering of real decks whose two styles disagree: text boxes with no
//! own size are drawn at the environment's size (12, 11, 24, 14 pt) and alignment (centre), while
//! the master's Other style said 18 pt, left.
#![allow(clippy::unwrap_used)]

use deckcraft_model::resolve::{Ctx, para, run};
use deckcraft_model::text::Align;
use deckcraft_model::{PhType, Presentation, Shape};

use super::{MASTER_ID, anchor, drawing, fsp, master_style, placeholder, slide_atom, solid_background, streams_full_env, text_box};
use crate::doc::rt;
use crate::record::build::{atom, container};
use crate::text::tests::{cf_bytes, pf_bytes};

const TX_OTHER: u16 = 4;

/// The environment's Other style: centred, 12 pt, font 0 (Arial).
fn env_other() -> Vec<u8> {
    master_style(TX_OTHER, &pf_bytes(1, false), &cf_bytes(false, 0, 12, [0, 0, 0]))
}

/// A main master whose Other style says left, 18 pt, font 1.
fn master() -> Vec<u8> {
    let scheme: Vec<u8> = [0xFFFFFFu32, 0x000000, 0x808080, 0x000099, 0x00CC00, 0x0000FF, 0x00FF00, 0xFF0000]
        .iter()
        .flat_map(|c| [(c >> 16) as u8, (c >> 8) as u8, *c as u8, 0])
        .collect();
    container(
        rt::MAIN_MASTER,
        0,
        &[
            slide_atom(1, 0, 0),
            atom(rt::COLOR_SCHEME, 1, &scheme),
            master_style(0, &pf_bytes(1, false), &cf_bytes(true, 0, 44, [0x11, 0x22, 0x33])),
            master_style(1, &pf_bytes(0, true), &cf_bytes(false, 0, 28, [0, 0, 0])),
            master_style(TX_OTHER, &pf_bytes(0, false), &cf_bytes(false, 1, 18, [0, 0, 0])),
            drawing(Some(solid_background(0x0000_00FF)), &[]),
        ],
    )
}

/// A StyleTextPropAtom for `n` characters: one paragraph run with no PF fields, one character run
/// whose CF stores only bold (or, with `size`, bold and that size).
fn style(n: u32, size: Option<u16>) -> Vec<u8> {
    let mut v = n.to_le_bytes().to_vec();
    v.extend_from_slice(&0u16.to_le_bytes());
    v.extend_from_slice(&0u32.to_le_bytes()); // empty TextPFException
    v.extend_from_slice(&n.to_le_bytes());
    match size {
        None => {
            v.extend_from_slice(&0x0000_0001u32.to_le_bytes());
            v.extend_from_slice(&0u16.to_le_bytes());
        }
        Some(sz) => {
            v.extend_from_slice(&0x0002_0001u32.to_le_bytes());
            v.extend_from_slice(&0u16.to_le_bytes());
            v.extend_from_slice(&sz.to_le_bytes());
        }
    }
    v
}

/// Slide: an unsized text box "Plain", a text box "Sized" storing 20 pt, and a body placeholder "Body".
fn slide_record() -> Vec<u8> {
    let tb = |spid: u32, top: i16, text: &str, size: Option<u16>| {
        container(
            rt::SP_CONTAINER,
            0,
            &[
                fsp(202, spid, 0xA00),
                anchor(top, 500, 3000, top + 300),
                text_box(4, text, &[atom(rt::STYLE_TEXT_PROP, 0, &style(u32::try_from(text.chars().count() + 1).unwrap(), size))]),
            ],
        )
    };
    let body = container(rt::SP_CONTAINER, 0, &[fsp(1, 2050, 0xA00), anchor(2000, 500, 5000, 3000), placeholder(0x0E), text_box(1, "Body", &[])]);
    container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing(None, &[tb(2049, 400, "Plain", None), tb(2051, 1000, "Sized", Some(20)), body])])
}

fn import() -> Presentation {
    let (cu, doc, pics) = streams_full_env(0xE391_C05F, master(), slide_record(), &[], &[], &[], &[env_other()]);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

fn shape<'a>(p: &'a Presentation, text: &str) -> &'a Shape {
    p.slides[0]
        .shapes
        .iter()
        .find(|s| s.text.as_ref().is_some_and(|t| t.paragraphs.iter().any(|pa| pa.runs.iter().any(|r| r.text.contains(text)))))
        .unwrap_or_else(|| panic!("no shape with text {text:?}"))
}

/// (size, typeface, alignment) of the shape's first run/paragraph, fully resolved.
fn resolved(p: &Presentation, text: &str) -> (f64, String, Option<Align>) {
    let s = &p.slides[0];
    let sh = shape(p, text);
    let ctx = Ctx::for_slide(p, s).unwrap();
    let pa = &sh.text.as_ref().unwrap().paragraphs[0];
    let props = pa.runs.first().map(|r| r.props.clone()).unwrap_or_default();
    let r = run(&ctx, sh, pa, &props);
    let font = r.font.clone().unwrap_or_default();
    let font = match font.as_str() {
        "+mn-lt" => ctx.master.theme.fonts.minor.latin.clone(),
        "+mj-lt" => ctx.master.theme.fonts.major.latin.clone(),
        _ => font,
    };
    (r.size.unwrap_or(0.0), font, para(&ctx, sh, pa).align)
}

#[test]
fn unsized_text_box_takes_the_environment_other_size() {
    assert_eq!(resolved(&import(), "Plain").0, 12.0);
}

#[test]
fn unsized_text_box_takes_the_environment_other_typeface() {
    assert_eq!(resolved(&import(), "Plain").1, "Arial");
}

#[test]
fn text_box_without_own_alignment_takes_the_environment_other_alignment() {
    assert_eq!(resolved(&import(), "Plain").2, Some(Align::Center));
}

#[test]
fn stored_size_still_wins() {
    // Control.
    assert_eq!(resolved(&import(), "Sized").0, 20.0);
}

#[test]
fn body_placeholder_keeps_the_master_body_style() {
    // Control: placeholders still inherit from the main master (Body: 28 pt).
    let p = import();
    assert_eq!(resolved(&p, "Body").0, 28.0);
    assert!(shape(&p, "Body").ph_type().is_some_and(|t| matches!(t, PhType::Body | PhType::Obj)));
}

#[test]
fn master_other_style_is_kept_on_the_master() {
    // Control: the master's own Other style (used by its footer-family placeholders) is unchanged.
    let p = import();
    let lvl = p.masters[0].other_style.level(0).cloned().unwrap_or_default();
    assert_eq!(lvl.run.size, Some(18.0));
}
