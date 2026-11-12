//! Bullets and symbol text in the legacy "Zapf Dingbats" font (usually not installed) draw the
//! characters of the Adobe ZapfDingbats encoding, as PowerPoint does (its PDF text layer holds
//! U+25C6 for a Zapf Dingbats `u` bullet), never the ASCII letter at the code.

use deckcraft_fonts::FontDb;
use deckcraft_text::{map_symbol_bullet, symbol_char};

const TABLE: [(char, char); 10] = [
    ('3', '\u{2713}'),
    ('4', '\u{2714}'),
    ('H', '\u{2605}'),
    ('l', '\u{25CF}'),
    ('n', '\u{25A0}'),
    ('q', '\u{2751}'),
    ('s', '\u{25B2}'),
    ('t', '\u{25BC}'),
    ('u', '\u{25C6}'),
    ('v', '\u{2756}'),
];

#[test]
fn zapf_dingbats_bullets_use_the_zapf_encoding() {
    for family in ["Zapf Dingbats", "ZapfDingbats", "ITC Zapf Dingbats", "zapf dingbats"] {
        for (code, want) in TABLE {
            assert_eq!(map_symbol_bullet(&code.to_string(), Some(family)), want.to_string(), "{family} {code:?}");
            let pua = char::from_u32(0xF000 | code as u32).unwrap();
            assert_eq!(map_symbol_bullet(&pua.to_string(), Some(family)), want.to_string(), "{family} U+F0{:02X}", code as u32);
        }
    }
}

#[test]
fn zapf_dingbats_text_maps_without_the_font() {
    // Inter is not Zapf Dingbats, so the codes map to their Unicode characters.
    let face = FontDb::global().face("Inter", "Regular");
    for (code, want) in TABLE {
        assert_eq!(symbol_char(&face, "Zapf Dingbats", code), Some(want), "{code:?}");
        let pua = char::from_u32(0xF000 | code as u32).unwrap();
        assert_eq!(symbol_char(&face, "Zapf Dingbats", pua), Some(want), "U+F0{:02X}", code as u32);
    }
}

#[test]
fn other_fonts_are_unchanged() {
    // Controls: Wingdings keeps its own shapes, Monotype Sorts (a Zapf Dingbats clone) maps the same, Arial is no symbol font.
    assert_eq!(map_symbol_bullet("q", Some("Wingdings")), "\u{2751}");
    assert_eq!(map_symbol_bullet("u", Some("Monotype Sorts")), "\u{25C6}");
    let face = FontDb::global().face("Inter", "Regular");
    assert_eq!(symbol_char(&face, "Arial", 'u'), None);
}
