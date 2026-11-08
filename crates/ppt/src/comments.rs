//! Slide comments: `Comment10Container` records in a slide's `___PPT10` programmable tag
//! ([MS-PPT] SlideProgTagsContainer, PP10SlideBinaryTagExtension, Comment10Container).

use deckcraft_model::Comment;

use crate::record::{Rec, Records};

const PROG_TAGS: u16 = 0x1388;
const PROG_BINARY_TAG: u16 = 0x138A;
const BINARY_TAG_DATA_BLOB: u16 = 0x138B;
const CSTRING: u16 = 0x0FBA;
const COMMENT10: u16 = 0x2EE0;
const COMMENT10_ATOM: u16 = 0x2EE1;

/// The tag name whose binary tag holds the comments; the other `___PPTn` tags hold other data.
const COMMENTS_TAG: &str = "___PPT10";

/// The `Comment10Atom` body: index (4), SYSTEMTIME (16), anchor point (8).
const COMMENT10_ATOM_LEN: usize = 28;

/// Comments beyond this many on one slide are dropped.
const MAX_COMMENTS: usize = 10_000;

/// Master units per point: 576 per inch, 72 points per inch.
const MASTER_UNITS_PER_POINT: f64 = 8.0;

/// The comments of a `SlideContainer`, in file order.
pub(crate) fn slide_comments(slide: &Rec) -> Vec<Comment> {
    let mut out = Vec::new();
    let Some(tags) = slide.child(PROG_TAGS) else { return out };
    for tag in tags.children_of(PROG_BINARY_TAG) {
        let mut kids = tag.children();
        let Some(name) = kids.next().filter(|r| r.kind == CSTRING && r.instance == 0) else { continue };
        if cstring(&name) != COMMENTS_TAG {
            continue;
        }
        let Some(blob) = kids.find(|r| r.kind == BINARY_TAG_DATA_BLOB) else { continue };
        for rec in Records::new(blob.data) {
            if rec.kind != COMMENT10 || !rec.is_container() {
                continue;
            }
            if let Some(c) = comment(&rec) {
                out.push(c);
                if out.len() >= MAX_COMMENTS {
                    return out;
                }
            }
        }
    }
    out
}

/// One `Comment10Container`: its strings and its `Comment10Atom`.
fn comment(rec: &Rec) -> Option<Comment> {
    let mut author = String::new();
    let mut text = String::new();
    let mut initials = String::new();
    let mut atom = None;
    for r in rec.children() {
        match (r.kind, r.instance) {
            (CSTRING, 0) => author = cstring(&r),
            (CSTRING, 1) => text = cstring(&r).replace('\r', "\n"),
            (CSTRING, 2) => initials = cstring(&r),
            (COMMENT10_ATOM, _) if atom.is_none() => atom = Some(r),
            _ => {}
        }
    }
    let atom = atom.filter(|a| a.data.len() >= COMMENT10_ATOM_LEN)?;
    let date = system_time(&atom);
    let x = atom.i32(20).unwrap_or(0) as f64 / MASTER_UNITS_PER_POINT;
    let y = atom.i32(24).unwrap_or(0) as f64 / MASTER_UNITS_PER_POINT;
    Some(Comment { author, initials, text, date, x, y, ..Default::default() })
}

/// A `CString` record's UTF-16LE text, up to the first NUL.
fn cstring(rec: &Rec) -> String {
    let units: Vec<u16> = rec.data.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).take_while(|&u| u != 0).collect();
    String::from_utf16_lossy(&units)
}

/// The `Comment10Atom`'s SYSTEMTIME as ISO 8601, or empty when it is zero or out of range.
fn system_time(atom: &Rec) -> String {
    let field = |i: usize| atom.u16(4 + i * 2).unwrap_or(0);
    let (year, month, day) = (field(0), field(1), field(3));
    let (hour, minute, second, millis) = (field(4), field(5), field(6), field(7));
    let zero = (0..8).all(|i| field(i) == 0);
    if zero || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return String::new();
    }
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{millis:03}")
}

#[cfg(test)]
#[path = "tests_comments.rs"]
mod tests;
