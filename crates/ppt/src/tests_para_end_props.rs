//! A .ppt paragraph's end-of-paragraph formatting comes from its paragraph mark: the CR that ends it, or,
//! for the last paragraph, the extra character the StyleTextPropAtom's runs count beyond the text
//! ([MS-PPT] 2.9.44). PowerPoint sizes an empty trailing line (text ending in a U+000B line break) from
//! that mark; a bottom-anchored title "Title" + U+000B whose first letter is 54 pt and whose mark is
//! 20 pt keeps a 20 pt last line, not a 54 pt one.
#![allow(clippy::unwrap_used)]

use deckcraft_model::text::Paragraph;
use deckcraft_model::{Presentation, Shape};

use super::{MASTER_ID, anchor, drawing, fsp, master_style, slide_atom, solid_background, streams_full_env, text_box};
use crate::doc::rt;
use crate::record::build::{atom, container};
use crate::text::tests::{cf_bytes, pf_bytes};

const TX_OTHER: u16 = 4;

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
            master_style(TX_OTHER, &pf_bytes(0, false), &cf_bytes(false, 0, 18, [0, 0, 0])),
            drawing(Some(solid_background(0x0000_00FF)), &[]),
        ],
    )
}

/// A StyleTextPropAtom: one paragraph run covering `n` characters (text + 1) with no PF fields, then the
/// given character runs (count, Some(size) or None for an empty TextCFException).
fn style(n: u32, runs: &[(u32, Option<u16>)]) -> Vec<u8> {
    assert_eq!(runs.iter().map(|r| r.0).sum::<u32>(), n, "character runs must cover text + 1");
    let mut v = n.to_le_bytes().to_vec();
    v.extend_from_slice(&0u16.to_le_bytes());
    v.extend_from_slice(&0u32.to_le_bytes());
    for &(count, size) in runs {
        v.extend_from_slice(&count.to_le_bytes());
        match size {
            None => v.extend_from_slice(&0u32.to_le_bytes()),
            Some(sz) => {
                v.extend_from_slice(&0x0002_0000u32.to_le_bytes()); // size only
                v.extend_from_slice(&sz.to_le_bytes());
            }
        }
    }
    v
}

fn tb(spid: u32, top: i16, text: &str, runs: &[(u32, Option<u16>)]) -> Vec<u8> {
    let n = u32::try_from(text.encode_utf16().count() + 1).unwrap();
    container(
        rt::SP_CONTAINER,
        0,
        &[fsp(202, spid, 0xA00), anchor(top, 500, 3000, top + 300), text_box(4, text, &[atom(rt::STYLE_TEXT_PROP, 0, &style(n, runs))])],
    )
}

fn import() -> Presentation {
    let shapes = [
        // "Title" + VT + mark: 'T' 54 pt, "itle\v" unset, mark 20 pt.
        tb(2049, 300, "Title\u{0B}", &[(1, Some(54)), (5, None), (1, Some(20))]),
        // "One" CR "Two" + mark: 'O' 40, "ne" unset, CR 10, "Two" unset, mark 30.
        tb(2050, 900, "One\rTwo", &[(1, Some(40)), (2, None), (1, Some(10)), (3, None), (1, Some(30))]),
        // Control: everything 24 pt.
        tb(2051, 1500, "Same", &[(5, Some(24))]),
    ];
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing(None, &shapes)]);
    let (cu, doc, pics) = streams_full_env(0xE391_C05F, master(), slide, &[], &[], &[], &[]);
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

fn paras<'a>(p: &'a Presentation, text: &str) -> &'a [Paragraph] {
    &shape(p, text).text.as_ref().unwrap().paragraphs
}

#[test]
fn trailing_line_break_paragraph_ends_in_the_mark_size() {
    let p = import();
    assert_eq!(paras(&p, "itle")[0].end_props.size, Some(20.0));
}

#[test]
fn first_letter_keeps_its_own_size() {
    // Control.
    let p = import();
    let first = paras(&p, "itle")[0].runs.iter().find(|r| r.text.starts_with('T')).unwrap();
    assert_eq!(first.props.size, Some(54.0));
}

#[test]
fn each_paragraph_ends_in_its_own_mark_size() {
    let p = import();
    let ps = paras(&p, "Two");
    assert_eq!(ps.len(), 2);
    assert_eq!(ps[0].end_props.size, Some(10.0), "CR between paragraphs");
    assert_eq!(ps[1].end_props.size, Some(30.0), "terminating character");
}

#[test]
fn uniform_text_ends_in_the_same_size() {
    // Control.
    assert_eq!(paras(&import(), "Same")[0].end_props.size, Some(24.0));
}
