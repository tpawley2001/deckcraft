//! Slide-jump hyperlinks whose `ExHyperlinkContainer` ([MS-PPT] 2.10.16) stores only a friendly
//! name take their location from the `_PID_HLINKS` property ([MS-OSHARED] 2.3.3.1.20) of the
//! `\u{5}DocumentSummaryInformation` stream: the i-th hyperlink of the `ExObjListContainer` is the
//! i-th entry, and the slide id in "slideId,slideIndex,title" picks the slide (index and title are
//! stale), as PowerPoint resolves them.
#![allow(clippy::unwrap_used)]

use deckcraft_model::text::Action;

use super::{MASTER_ID, SLIDE_ID, anchor, drawing, fsp, le32, slide_atom, streams_with, utf16};
use crate::doc::rt;
use crate::record::build::{atom, container};

const FMTID_DSI: [u8; 16] = [0x02, 0xD5, 0xCD, 0xD5, 0x9C, 0x2E, 0x1B, 0x10, 0x93, 0x97, 0x08, 0x00, 0x2B, 0x2C, 0xF9, 0xAE];
const FMTID_USER: [u8; 16] = [0x05, 0xD5, 0xCD, 0xD5, 0x9C, 0x2E, 0x1B, 0x10, 0x93, 0x97, 0x08, 0x00, 0x2B, 0x2C, 0xF9, 0xAE];

/// An `ExHyperlinkContainer` with only its friendly name, as older PowerPoint wrote slide jumps.
fn friendly_only(id: u32, friendly: &str) -> Vec<u8> {
    container(rt::EX_HYPERLINK, 0, &[atom(rt::EX_HYPERLINK_ATOM, 0, &id.to_le_bytes()), atom(rt::CSTRING, 0, &utf16(friendly))])
}

/// An `ExHyperlinkContainer` with its own location string (instance 3).
fn with_location(id: u32, location: &str) -> Vec<u8> {
    container(
        rt::EX_HYPERLINK,
        0,
        &[atom(rt::EX_HYPERLINK_ATOM, 0, &id.to_le_bytes()), atom(rt::CSTRING, 0, &utf16("Slide 1")), atom(rt::CSTRING, 3, &utf16(location))],
    )
}

/// A rectangle whose click is a hyperlink action of `link_type` to `exHyperlinkId` `link_id`.
fn shape(spid: u32, link_type: u8, link_id: u32) -> Vec<u8> {
    let mut body = le32(&[0, link_id]);
    body.extend_from_slice(&[4, 0, 0, 0, link_type, 0, 0, 0]);
    let info = container(rt::INTERACTIVE_INFO, 0, &[atom(rt::INTERACTIVE_INFO_ATOM, 0, &body)]);
    container(rt::SP_CONTAINER, 0, &[fsp(1, spid, 0xA00), anchor(100, 100, 200, 200), container(rt::CLIENT_DATA, 0, &[info])])
}

/// A `VT_LPWSTR` typed value: type, padding, cch (with the NUL), UTF-16LE, padded to 4 bytes.
fn lpwstr(s: &str) -> Vec<u8> {
    let units: Vec<u16> = s.encode_utf16().chain([0]).collect();
    let mut b = Vec::new();
    b.extend(0x1Fu16.to_le_bytes());
    b.extend(0u16.to_le_bytes());
    b.extend((units.len() as u32).to_le_bytes());
    for u in units {
        b.extend(u.to_le_bytes());
    }
    while b.len() % 4 != 0 {
        b.push(0);
    }
    b
}

fn vt_i4(v: i32) -> Vec<u8> {
    let mut b = Vec::new();
    b.extend(3u16.to_le_bytes());
    b.extend(0u16.to_le_bytes());
    b.extend(v.to_le_bytes());
    b
}

/// A DocumentSummaryInformation stream: an empty first section and a user-defined section whose
/// dictionary names PID 2 `_PID_HLINKS`, a `VT_BLOB` holding the hyperlinks `(target, location)`
/// as PowerPoint writes them (dwHash 7, dwApp 6, dwOfficeInstance 0, dwInfo 7).
fn dsi(hlinks: &[(&str, &str)]) -> Vec<u8> {
    // The blob: cElements (6 per hyperlink), then six typed values per hyperlink.
    let mut vec = ((hlinks.len() * 6) as u32).to_le_bytes().to_vec();
    for (target, location) in hlinks {
        for v in [7, 6, 0, 7] {
            vec.extend(vt_i4(v));
        }
        vec.extend(lpwstr(target));
        vec.extend(lpwstr(location));
    }
    let mut blob = Vec::new();
    blob.extend(0x41u16.to_le_bytes());
    blob.extend(0u16.to_le_bytes());
    blob.extend((vec.len() as u32).to_le_bytes());
    blob.extend(vec);
    // Dictionary (PID 0): one entry, PID 2 -> "_PID_HLINKS" (code page 1252, cch with the NUL).
    let mut dict = Vec::new();
    dict.extend(1u32.to_le_bytes());
    dict.extend(2u32.to_le_bytes());
    dict.extend(12u32.to_le_bytes());
    dict.extend(b"_PID_HLINKS\0");
    while dict.len() % 4 != 0 {
        dict.push(0);
    }
    // Code page (PID 1): VT_I2 1252.
    let mut cp = Vec::new();
    cp.extend(2u16.to_le_bytes());
    cp.extend(0u16.to_le_bytes());
    cp.extend(1252u16.to_le_bytes());
    cp.extend([0, 0]);
    let values = [(0u32, dict), (1, cp), (2, blob)];
    let section = |props: &[(u32, Vec<u8>)]| {
        let head = 8 + 8 * props.len();
        let total = head + props.iter().map(|(_, v)| v.len()).sum::<usize>();
        let mut s = Vec::new();
        s.extend((total as u32).to_le_bytes());
        s.extend((props.len() as u32).to_le_bytes());
        let mut off = head;
        for (pid, v) in props {
            s.extend(pid.to_le_bytes());
            s.extend((off as u32).to_le_bytes());
            off += v.len();
        }
        for (_, v) in props {
            s.extend(v);
        }
        s
    };
    let first = section(&[]);
    let second = section(&values);
    let mut s = Vec::new();
    s.extend([0xFE, 0xFF]);
    s.extend(0u16.to_le_bytes());
    s.extend(0x0002_0105u32.to_le_bytes());
    s.extend([0u8; 16]);
    s.extend(2u32.to_le_bytes());
    let first_at = 28 + 2 * 20;
    s.extend(FMTID_DSI);
    s.extend((first_at as u32).to_le_bytes());
    s.extend(FMTID_USER);
    s.extend(((first_at + first.len()) as u32).to_le_bytes());
    s.extend(first);
    s.extend(second);
    s
}

/// Import a one-slide deck whose ExObjList holds `links` (in this record order), whose slide has one
/// shape per click `(link type, exHyperlinkId)`, with `dsi` as its DocumentSummaryInformation.
fn clicks(links: &[Vec<u8>], clicks: &[(u8, u32)], dsi: Option<Vec<u8>>) -> (Vec<Option<Action>>, deckcraft_model::SlideId) {
    let mut kids = vec![atom(0x040A, 0, &40u32.to_le_bytes())];
    kids.extend_from_slice(links);
    let list = container(rt::EX_OBJ_LIST, 0, &kids);
    let shapes: Vec<Vec<u8>> = clicks.iter().enumerate().map(|(i, &(ty, id))| shape(2049 + i as u32, ty, id)).collect();
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing(None, &shapes)]);
    let (cu, doc, pics) = streams_with(0xE391_C05F, slide, &[list]);
    let mut all: Vec<(&str, &[u8])> = vec![("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)];
    if let Some(d) = &dsi {
        all.push(("\u{5}DocumentSummaryInformation", d));
    }
    let p = crate::import(&crate::cfb::build(&all)).unwrap();
    let s = &p.slides[0];
    assert_eq!(s.shapes.len(), clicks.len());
    (s.shapes.iter().map(|s| s.click.as_ref().map(|h| h.action.clone())).collect(), s.id)
}

/// The i-th ExHyperlink (record order, not id order) takes the i-th `_PID_HLINKS` location; the slide
/// id wins over the stale index and title; an unknown slide id is no link.
#[test]
fn friendly_only_slide_jumps_take_their_slide_from_pid_hlinks() {
    let links = [friendly_only(12, "Slide 4"), friendly_only(10, "Slide 2"), friendly_only(11, "Slide 9")];
    let hl = dsi(&[("", "999,4,Slide 4"), ("", &format!("{SLIDE_ID},2,Slide 2")), ("", &format!("{SLIDE_ID},9,Slide 9"))]);
    let (got, slide) = clicks(&links, &[(7, 10), (7, 11), (7, 12)], Some(hl));
    assert_eq!(got, vec![Some(Action::Slide { slide }), Some(Action::Slide { slide }), None]);
}

/// Control: without a DocumentSummaryInformation stream a friendly-only slide jump stays no link.
#[test]
fn without_pid_hlinks_friendly_only_jumps_stay_unresolved() {
    let (got, _) = clicks(&[friendly_only(10, "Slide 1")], &[(7, 10)], None);
    assert_eq!(got, vec![None]);
}

/// Control: a location stored in the ExHyperlink itself wins over `_PID_HLINKS`.
#[test]
fn a_stored_location_wins_over_pid_hlinks() {
    let links = [with_location(10, "999,1,Gone"), friendly_only(11, "Slide 1")];
    let hl = dsi(&[("", &format!("{SLIDE_ID},1,Slide 1")), ("", &format!("{SLIDE_ID},1,Slide 1"))]);
    let (got, slide) = clicks(&links, &[(7, 10), (7, 11)], Some(hl));
    assert_eq!(got, vec![None, Some(Action::Slide { slide })]);
}

/// A truncated `_PID_HLINKS` blob never panics; the import still succeeds.
#[test]
fn a_truncated_pid_hlinks_blob_is_ignored() {
    let mut hl = dsi(&[("", &format!("{SLIDE_ID},1,Slide 1"))]);
    let n = hl.len();
    hl.truncate(n - 10);
    let (got, _) = clicks(&[friendly_only(10, "Slide 1")], &[(7, 10)], Some(hl));
    assert_eq!(got.len(), 1);
}
