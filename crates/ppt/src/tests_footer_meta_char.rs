//! A .ppt main master's footer placeholder text whose first character is the footer field's
//! stand-in "*", marked by a FooterMCAtom (RT_FooterMetaCharAtom 0x0FFA, [MS-PPT] FooterMCAtom).
//! Slides that turn the footer on without a FooterAtom show the master's text: PowerPoint draws
//! it without the "*" and in the formatting of the text's own run (measured on a government
//! deck: "FEA-PMO ..." in 12 pt bold, where the "* " run is 14 pt regular).
#![allow(clippy::unwrap_used)]

use deckcraft_model::resolve::{Ctx, run};
use deckcraft_model::{PhType, Presentation};

use super::{anchor, fsp, master_with, placeholder, slide, streams_with_master, text_box};
use crate::doc::rt;
use crate::record::build::{atom, container};
use crate::text::tests::pf_bytes;

const HEADERS_FOOTERS: u16 = 0x0FD9;
const HEADERS_FOOTERS_ATOM: u16 = 0x0FDA;
const FOOTER_MC: u16 = 0x0FFA;
/// fHasDate | fHasUserDate | fHasSlideNumber | fHasFooter, no FooterAtom / UserDateAtom.
const FLAGS: u16 = 1 | (1 << 2) | (1 << 3) | (1 << 5);
const FOOTER: &str = "* FEA-PMO ONLY--DRAFT DISCUSSION DOCUMENT--";

fn hf() -> Vec<u8> {
    let mut a = 0i16.to_le_bytes().to_vec();
    a.extend_from_slice(&FLAGS.to_le_bytes());
    container(HEADERS_FOOTERS, 3, &[atom(HEADERS_FOOTERS_ATOM, 0, &a)])
}

/// A character run of `count` characters: bold flag, font index 0, `size` pt.
fn cf_run(count: u32, bold: bool, size: u16) -> Vec<u8> {
    let mut v = count.to_le_bytes().to_vec();
    let masks: u32 = (1 << 16) | (1 << 17) | u32::from(bold);
    v.extend_from_slice(&masks.to_le_bytes());
    if bold {
        v.extend_from_slice(&1u16.to_le_bytes());
    }
    v.extend_from_slice(&0u16.to_le_bytes());
    v.extend_from_slice(&size.to_le_bytes());
    v
}

fn footer_ph() -> Vec<u8> {
    let n = u32::try_from(FOOTER.encode_utf16().count()).unwrap() + 1;
    let mut style = n.to_le_bytes().to_vec();
    style.extend_from_slice(&0u16.to_le_bytes());
    style.extend_from_slice(&pf_bytes(1, false));
    style.extend(cf_run(2, false, 14));
    style.extend(cf_run(n - 2, true, 12));
    let extra = [atom(rt::STYLE_TEXT_PROP, 0, &style), atom(FOOTER_MC, 0, &0u32.to_le_bytes())];
    container(rt::SP_CONTAINER, 0, &[fsp(1, 1031, 0xA00), anchor(4100, 3500, 5400, 4250), placeholder(0x09), text_box(4, FOOTER, &extra)])
}

fn import() -> Presentation {
    let (cu, doc, pics) = streams_with_master(0xE391_C05F, master_with(&[footer_ph()]), slide(), &[hf()]);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

fn footer_text(p: &Presentation) -> String {
    let s = p.slides[0].shapes.iter().find(|s| s.ph_type() == Some(PhType::Footer)).expect("a footer on the slide");
    s.text
        .as_ref()
        .unwrap()
        .paragraphs
        .iter()
        .map(|para| para.runs.iter().map(|r| r.text.as_str()).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn footer_field_marker_is_not_drawn() {
    let t = footer_text(&import());
    assert!(!t.contains('*'), "footer {t:?}");
    assert_eq!(t.trim_start(), "FEA-PMO ONLY--DRAFT DISCUSSION DOCUMENT--");
}

#[test]
fn footer_takes_its_text_run_formatting() {
    let p = import();
    let s = &p.slides[0];
    let shape = s.shapes.iter().find(|sh| sh.ph_type() == Some(PhType::Footer)).unwrap();
    let ctx = Ctx::for_slide(&p, s).unwrap();
    let para = &shape.text.as_ref().unwrap().paragraphs[0];
    let r = para.runs.iter().find(|r| r.text.contains("FEA")).expect("a run with the footer text");
    let rp = run(&ctx, shape, para, &r.props);
    assert_eq!(rp.bold, Some(true), "bold");
    assert!((rp.size.unwrap_or(0.0) - 12.0).abs() < 1e-9, "size {:?}", rp.size);
}
