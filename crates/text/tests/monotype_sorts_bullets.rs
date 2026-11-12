//! Text in "Monotype Sorts" (Monotype's clone of Zapf Dingbats, same codes; usually not installed)
//! draws the characters of the Adobe ZapfDingbats encoding, like Zapf Dingbats itself: a bullet `n`
//! is a black square, `l` a black circle, never the ASCII letter at the code.

use deckcraft_fonts::FontDb;
use deckcraft_text::{map_symbol_bullet, symbol_char};

const TABLE: [(char, char); 8] = [
    ('n', '\u{25A0}'),
    ('l', '\u{25CF}'),
    ('u', '\u{25C6}'),
    ('v', '\u{2756}'),
    ('q', '\u{2751}'),
    ('H', '\u{2605}'),
    ('4', '\u{2714}'),
    ('\u{A8}', '\u{2663}'),
];

#[test]
fn monotype_sorts_bullets_use_the_zapf_encoding() {
    for family in ["Monotype Sorts", "monotype sorts", " MONOTYPE SORTS "] {
        for (code, want) in TABLE {
            assert_eq!(map_symbol_bullet(&code.to_string(), Some(family)), want.to_string(), "{family} {code:?}");
            let pua = char::from_u32(0xF000 | code as u32).unwrap();
            assert_eq!(map_symbol_bullet(&pua.to_string(), Some(family)), want.to_string(), "{family} U+F0{:02X}", code as u32);
        }
    }
}

#[test]
fn monotype_sorts_text_maps_without_the_font() {
    // Inter is not Monotype Sorts, so the codes map to their Unicode characters.
    let face = FontDb::global().face("Inter", "Regular");
    for (code, want) in TABLE {
        assert_eq!(symbol_char(&face, "Monotype Sorts", code), Some(want), "{code:?}");
        let pua = char::from_u32(0xF000 | code as u32).unwrap();
        assert_eq!(symbol_char(&face, "Monotype Sorts", pua), Some(want), "U+F0{:02X}", code as u32);
    }
}

#[test]
fn other_fonts_are_unchanged() {
    // Guard (passes today): Zapf Dingbats keeps its table, "Monotype Sorts 2" (another encoding)
    // and text fonts are not Zapf Dingbats.
    assert_eq!(map_symbol_bullet("n", Some("Zapf Dingbats")), "\u{25A0}");
    assert_ne!(map_symbol_bullet("n", Some("Monotype Sorts 2")), "\u{25A0}");
    let face = FontDb::global().face("Inter", "Regular");
    assert_eq!(symbol_char(&face, "Arial", 'n'), None);
    assert_eq!(symbol_char(&face, "Monotype Sorts 2", 'n'), None);
}
