//! MT Extra (Design Science) codes used by Equation Editor / MathType WMF previews map to the
//! Unicode characters PowerPoint draws. Table: Mozilla MathML project, "MathType Extra Font" encoding
//! (https://www-archive.mozilla.org/projects/mathml/fonts/encoding/mtextra).

use deckcraft_text::mt_extra_unicode;

#[test]
fn single_codepoint_rows_map_to_unicode() {
    let rows: &[(u32, char)] = &[
        (0x20, ' '),
        (0x23, '\u{0300}'),
        (0x24, '\u{0302}'),
        (0x25, '\u{0303}'),
        (0x26, '\u{0307}'),
        (0x3C, '\u{25C3}'),
        (0x3E, '\u{25B9}'),
        (0x43, '\u{2210}'),
        (0x44, '\u{019B}'),
        (0x49, '\u{2229}'),
        (0x4B, '\u{2026}'),
        (0x4C, '\u{22EF}'),
        (0x4D, '\u{22EE}'),
        (0x4E, '\u{22F0}'),
        (0x4F, '\u{22F1}'),
        (0x51, '\u{2235}'),
        (0x55, '\u{222A}'),
        (0x60, '\u{2035}'),
        (0x61, '\u{21A6}'),
        (0x62, '\u{2195}'),
        (0x63, '\u{21D5}'),
        (0x66, '\u{227B}'),
        (0x68, '\u{210F}'),
        (0x6C, '\u{2113}'),
        (0x6D, '\u{2213}'),
        (0x6F, '\u{2218}'),
        (0x70, '\u{227A}'),
        (0x72, '\u{20D7}'),
        (0x73, '\u{20D6}'),
        (0x74, '\u{20E1}'),
        (0x76, '\u{20D1}'),
        (0x77, '\u{20D0}'),
        (0x7B, '\u{FE36}'),
        (0x7D, '\u{FE38}'),
    ];
    for &(code, want) in rows {
        assert_eq!(mt_extra_unicode(code), Some(want), "code {code:#04x}");
        assert_eq!(mt_extra_unicode(0xF000 | code), Some(want), "code U+F0{code:02X}");
    }
}

#[test]
fn pieces_and_unlisted_codes_have_no_single_character() {
    for code in [0x31, 0x32, 0x33, 0x34, 0x36, 0x37, 0x38, 0x75, 0x41, 0x7E, 0x1F0] {
        assert_eq!(mt_extra_unicode(code), None, "code {code:#x}");
    }
}
