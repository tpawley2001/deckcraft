//! Wingdings advance widths, in em, for codes PowerPoint's PDF export embeds with these widths
//! (the embedded Wingdings font's `/W` array, the same value in every deck measured): arrows,
//! the black diamond, the smiley, envelopes. Both the plain and the private-use (U+F0xx) forms.
#![allow(clippy::unwrap_used)]

use super::wingdings_advance;

const MEASURED: &[(u32, f64)] = &[
    (0xE0, 0.979),
    (0x75, 0.986),
    (0xE8, 1.067),
    (0xE4, 0.776),
    (0xE6, 0.776),
    (0x53, 0.650),
    (0x4A, 0.843),
    (0xA4, 0.891),
    (0xB2, 0.891),
    (0x2B, 1.132),
    (0x2D, 1.171),
];

fn s(cp: u32) -> String {
    char::from_u32(cp).unwrap().to_string()
}

#[test]
fn measured_codes_plain_and_private_use() {
    for &(code, adv) in MEASURED {
        assert_eq!(wingdings_advance(Some("Wingdings"), &s(code)), Some(adv), "U+{code:04X}");
        assert_eq!(wingdings_advance(Some("Wingdings"), &s(0xF000 + code)), Some(adv), "U+{:04X}", 0xF000 + code);
    }
}

#[test]
fn family_match_is_exact() {
    assert_eq!(wingdings_advance(Some(" wingdings "), "\u{F0E0}"), Some(0.979));
    assert_eq!(wingdings_advance(Some("Wingdings 2"), "\u{F0E0}"), None);
    assert_eq!(wingdings_advance(Some("Wingdings 3"), "\u{F075}"), None);
    assert_eq!(wingdings_advance(None, "\u{F0E8}"), None);
}

#[test]
fn existing_entries_unchanged() {
    for (code, adv) in [(0xDF, 0.979), (0xE7, 1.067), (0xD8, 0.794), (0x6C, 0.747), (0xA7, 0.458), (0xFC, 0.786), (0xF3, 1.060)] {
        assert_eq!(wingdings_advance(Some("Wingdings"), &s(0xF000 + code)), Some(adv), "U+F0{code:02X}");
    }
}
