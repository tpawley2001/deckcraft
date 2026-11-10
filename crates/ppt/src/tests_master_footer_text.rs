//! .ppt slides whose `SlideHeadersFootersContainer` ([MS-PPT] 2.4.15.1) turns the footer / fixed date on
//! without a `FooterAtom` / `UserDateAtom` show the main master's footer (0x09) / date (0x07)
//! placeholder text, as PowerPoint draws them. Field characters (GenericDateMCAtom) add no text.
#![allow(clippy::unwrap_used)]

use deckcraft_model::{PhType, Presentation};

use super::{anchor, fsp, master_with, placeholder, slide, streams_with_master, text_box, utf16};
use crate::doc::rt;
use crate::record::build::{atom, container};

const HEADERS_FOOTERS: u16 = 0x0FD9;
const HEADERS_FOOTERS_ATOM: u16 = 0x0FDA;
const CSTRING: u16 = 0x0FBA;
const HAS_DATE: u16 = 1 << 0;
const HAS_USER_DATE: u16 = 1 << 2;
const HAS_SLIDE_NUMBER: u16 = 1 << 3;
const HAS_FOOTER: u16 = 1 << 5;

fn hf(flags: u16, footer: Option<&str>, user_date: Option<&str>) -> Vec<u8> {
    let mut a = 0i16.to_le_bytes().to_vec();
    a.extend_from_slice(&flags.to_le_bytes());
    let mut kids = vec![atom(HEADERS_FOOTERS_ATOM, 0, &a)];
    kids.extend(user_date.map(|d| atom(CSTRING, 0, &utf16(d))));
    kids.extend(footer.map(|f| atom(CSTRING, 2, &utf16(f))));
    container(HEADERS_FOOTERS, 3, &kids)
}

/// Master placeholder `kind` holding `text` (with a GenericDateMCAtom at 0 when `date_field`).
fn ph(spid: u32, kind: u8, text: &str, date_field: bool, a: (i16, i16, i16, i16)) -> Vec<u8> {
    let extra = if date_field { vec![atom(rt::GENERIC_DATE_MC, 0, &0u32.to_le_bytes())] } else { vec![] };
    container(rt::SP_CONTAINER, 0, &[fsp(1, spid, 0xA00), anchor(a.0, a.1, a.2, a.3), placeholder(kind), text_box(4, text, &extra)])
}

/// Main master with date "*Hot Quarks 2006" (date field at 0), footer `footer`, slide number "*".
fn master_footers(footer: &str) -> Vec<Vec<u8>> {
    vec![
        ph(1030, 0x07, "*Hot Quarks 2006", true, (4100, 300, 1500, 4250)),
        ph(1031, 0x09, footer, false, (4100, 3500, 5400, 4250)),
        ph(1032, 0x08, "*", false, (4100, 5450, 5700, 4250)),
    ]
}

fn import(footer_on_master: &str, hf_rec: Vec<u8>) -> Presentation {
    let (cu, doc, pics) = streams_with_master(0xE391_C05F, master_with(&master_footers(footer_on_master)), slide(), &[hf_rec]);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

/// The plain text of the one slide's placeholder of `kind` (None when the slide has none).
fn ph_text(p: &Presentation, kind: PhType) -> Option<String> {
    let s = p.slides[0].shapes.iter().find(|s| s.ph_type() == Some(kind))?;
    let t = s.text.as_ref()?;
    Some(t.paragraphs.iter().map(|para| para.runs.iter().map(|r| r.text.as_str()).collect::<String>()).collect::<Vec<_>>().join("\n"))
}

#[test]
fn master_footer_text_used_without_footer_atom() {
    let p = import("Stefan Bathe", hf(HAS_SLIDE_NUMBER | HAS_FOOTER, None, None));
    assert_eq!(ph_text(&p, PhType::Footer).as_deref(), Some("Stefan Bathe"));
    assert_eq!(p.header_footer.footer_text, "Stefan Bathe");
}

#[test]
fn footer_atom_wins_over_master_text() {
    let p = import("Stefan Bathe", hf(HAS_FOOTER, Some("Quarterly review"), None));
    assert_eq!(ph_text(&p, PhType::Footer).as_deref(), Some("Quarterly review"));
}

/// A present but empty FooterAtom means an empty footer, not the master's text.
#[test]
fn empty_footer_atom_stays_empty() {
    let p = import("Stefan Bathe", hf(HAS_FOOTER, Some(""), None));
    assert_eq!(ph_text(&p, PhType::Footer).as_deref().unwrap_or(""), "");
}

/// The measured deck: flags 0x2D, no CStrings; PowerPoint prints "Hot Quarks 2006" (no `*`).
#[test]
fn master_fixed_date_text_used_without_user_date_atom() {
    let p = import("Stefan Bathe", hf(HAS_DATE | HAS_USER_DATE | HAS_SLIDE_NUMBER | HAS_FOOTER, None, None));
    assert_eq!(ph_text(&p, PhType::Date).as_deref(), Some("Hot Quarks 2006"));
    assert_eq!(ph_text(&p, PhType::Footer).as_deref(), Some("Stefan Bathe"));
    assert_eq!(p.header_footer.date_text, "Hot Quarks 2006");
}

#[test]
fn user_date_atom_wins_over_master_text() {
    let p = import("Stefan Bathe", hf(HAS_DATE | HAS_USER_DATE, None, Some("1 March 2001")));
    assert_eq!(ph_text(&p, PhType::Date).as_deref(), Some("1 March 2001"));
}

/// Footer off: no footer on the slide, whatever the master says.
#[test]
fn footer_off_shows_nothing() {
    let p = import("Stefan Bathe", hf(HAS_SLIDE_NUMBER, None, None));
    assert_eq!(ph_text(&p, PhType::Footer), None);
}
