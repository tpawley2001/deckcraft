//! Slide comments read from the `___PPT10` binary tag of a slide ([MS-PPT] Comment10Container).
#![allow(clippy::unwrap_used)]

use deckcraft_model::Comment;

use crate::record::Rec;
use crate::record::build::{atom, container};

const SLIDE: u16 = 0x03EE;
const CSTRING: u16 = 0x0FBA;
const PROG_TAGS: u16 = 0x1388;
const PROG_BINARY_TAG: u16 = 0x138A;
const BINARY_TAG_DATA_BLOB: u16 = 0x138B;
const COMMENT10: u16 = 0x2EE0;
const COMMENT10_ATOM: u16 = 0x2EE1;

fn utf16(s: &str) -> Vec<u8> {
    s.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

fn cstring(instance: u16, s: &str) -> Vec<u8> {
    atom(CSTRING, instance, &utf16(s))
}

/// Comment10Atom: index, SYSTEMTIME (8 x u16), anchor (x, y) in master units.
fn comment_atom(index: i32, time: [u16; 8], x: i32, y: i32) -> Vec<u8> {
    let mut b = index.to_le_bytes().to_vec();
    for v in time {
        b.extend_from_slice(&v.to_le_bytes());
    }
    b.extend_from_slice(&x.to_le_bytes());
    b.extend_from_slice(&y.to_le_bytes());
    assert_eq!(b.len(), 28);
    atom(COMMENT10_ATOM, 0, &b)
}

fn comment(author: Option<&str>, text: Option<&str>, initials: Option<&str>, atom: Vec<u8>) -> Vec<u8> {
    let mut kids = vec![];
    kids.extend(author.map(|s| cstring(0, s)));
    kids.extend(text.map(|s| cstring(1, s)));
    kids.extend(initials.map(|s| cstring(2, s)));
    kids.push(atom);
    container(COMMENT10, 0, &kids)
}

/// A programmable binary tag named `name` whose blob body is `records`.
fn tag(name: &str, records: &[Vec<u8>]) -> Vec<u8> {
    container(PROG_BINARY_TAG, 0, &[cstring(0, name), atom(BINARY_TAG_DATA_BLOB, 0, &records.concat())])
}

fn slide_with(tags: &[Vec<u8>]) -> Vec<Comment> {
    let bytes = container(SLIDE, 0, &[atom(0x03EF, 0, &[0; 24]), container(PROG_TAGS, 0, tags)]);
    let rec = Rec::at(&bytes, 0).unwrap();
    super::slide_comments(&rec)
}

const T1: [u16; 8] = [2024, 3, 5, 15, 9, 30, 5, 250];
const T2: [u16; 8] = [1999, 12, 5, 31, 23, 59, 59, 0];

#[test]
fn comments_are_read_in_order_with_all_fields() {
    let got = slide_with(&[tag(
        "___PPT10",
        &[
            // A SlideFlags10Atom-like record before the comments is ignored.
            atom(0x2EEA, 0, &[0; 4]),
            comment(Some("Ann Lee"), Some("Check this\rnumber"), Some("AL"), comment_atom(1, T1, 1152, 2016)),
            comment(Some("Bo"), Some("Second"), Some("B"), comment_atom(2, T2, 0, 72)),
        ],
    )]);
    assert_eq!(got.len(), 2);
    let a = &got[0];
    assert_eq!((a.author.as_str(), a.initials.as_str(), a.text.as_str()), ("Ann Lee", "AL", "Check this\nnumber"));
    assert_eq!(a.date, "2024-03-15T09:30:05.250");
    assert_eq!((a.x, a.y), (144.0, 252.0)); // 1152 / 8, 2016 / 8 (576 master units per inch)
    assert!(!a.resolved && a.replies.is_empty() && a.shape.is_none());
    let b = &got[1];
    assert_eq!((b.author.as_str(), b.text.as_str(), b.date.as_str()), ("Bo", "Second", "1999-12-31T23:59:59.000"));
    assert_eq!((b.x, b.y), (0.0, 9.0));
}

#[test]
fn missing_strings_and_a_zero_date_are_empty() {
    let got = slide_with(&[tag("___PPT10", &[comment(None, None, None, comment_atom(1, [0; 8], 8, 16))])]);
    assert_eq!(got.len(), 1);
    assert_eq!((got[0].author.as_str(), got[0].initials.as_str(), got[0].text.as_str(), got[0].date.as_str()), ("", "", "", ""));
    assert_eq!((got[0].x, got[0].y), (1.0, 2.0));
}

#[test]
fn only_the_ppt10_tag_holds_comments() {
    let c = || comment(Some("X"), Some("t"), Some("X"), comment_atom(1, T1, 0, 0));
    assert!(slide_with(&[tag("___PPT9", &[c()]), tag("___PPT12", &[c()]), tag("other", &[c()])]).is_empty());
    assert_eq!(slide_with(&[tag("___PPT9", &[c()]), tag("___PPT10", &[c()])]).len(), 1);
}

#[test]
fn broken_comments_are_skipped_without_panicking() {
    let short = container(COMMENT10, 0, &[cstring(0, "A"), atom(COMMENT10_ATOM, 0, &[0; 12])]);
    let no_atom = container(COMMENT10, 0, &[cstring(0, "A"), cstring(1, "t")]);
    let good = comment(Some("G"), Some("ok"), Some("G"), comment_atom(1, T1, 0, 0));
    let got = slide_with(&[tag("___PPT10", &[short, no_atom, good])]);
    assert_eq!(got.iter().map(|c| c.author.as_str()).collect::<Vec<_>>(), ["G"]);
    // Truncated blob bodies and slides without tags.
    let mut cut = tag("___PPT10", &[comment(Some("G"), None, None, comment_atom(1, T1, 0, 0))]);
    cut.truncate(cut.len() - 10);
    let _ = slide_with(&[cut]);
    assert!(slide_with(&[]).is_empty());
}

#[test]
fn slides_without_comments_have_none() {
    assert!(slide_with(&[tag("___PPT10", &[atom(0x2EEA, 0, &[0; 4])])]).is_empty());
}
