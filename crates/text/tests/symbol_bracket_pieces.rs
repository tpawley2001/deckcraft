//! Symbol-font bracket, brace and arrow pieces (Equation Editor builds tall brackets from them, one
//! character per piece) map through the Symbol encoding to the Unicode bracket-piece characters, not
//! to a bullet. Mapping source: unicode.org Public/MAPPINGS/VENDORS/APPLE/SYMBOL.TXT.

use deckcraft_text::map_symbol_bullet;

const PIECES: &[(u32, char)] = &[
    (0xBD, '\u{23D0}'),
    (0xBE, '\u{23AF}'),
    (0xD2, '\u{00AE}'),
    (0xD3, '\u{00A9}'),
    (0xD4, '\u{2122}'),
    (0xE2, '\u{00AE}'),
    (0xE3, '\u{00A9}'),
    (0xE4, '\u{2122}'),
    (0xE6, '\u{239B}'),
    (0xE7, '\u{239C}'),
    (0xE8, '\u{239D}'),
    (0xE9, '\u{23A1}'),
    (0xEA, '\u{23A2}'),
    (0xEB, '\u{23A3}'),
    (0xEC, '\u{23A7}'),
    (0xED, '\u{23A8}'),
    (0xEE, '\u{23A9}'),
    (0xEF, '\u{23AA}'),
    (0xF4, '\u{23AE}'),
    (0xF6, '\u{239E}'),
    (0xF7, '\u{239F}'),
    (0xF8, '\u{23A0}'),
    (0xF9, '\u{23A4}'),
    (0xFA, '\u{23A5}'),
    (0xFB, '\u{23A6}'),
    (0xFC, '\u{23AB}'),
    (0xFD, '\u{23AC}'),
    (0xFE, '\u{23AD}'),
];

fn map(code: u32) -> String {
    map_symbol_bullet(&char::from_u32(code).unwrap().to_string(), Some("Symbol"))
}

#[test]
fn symbol_pieces_map_to_unicode_bracket_pieces() {
    for &(code, want) in PIECES {
        assert_eq!(map(code), want.to_string(), "Symbol code {code:#04X}");
        assert_eq!(map(0xF000 | code), want.to_string(), "Symbol code U+F0{:02X}", code & 0xFF);
    }
}

#[test]
fn existing_symbol_entries_are_unchanged() {
    for (code, want) in [(0x28, '('), (0xE5, '\u{2211}'), (0xF2, '\u{222B}'), (0xF3, '\u{2320}'), (0xF5, '\u{2321}'), (0xB7, '\u{2022}')] {
        assert_eq!(map(code), want.to_string(), "Symbol code {code:#04X}");
    }
}

#[test]
fn an_unassigned_symbol_code_still_falls_back_to_a_bullet() {
    assert_eq!(map(0xFF), "\u{2022}");
}
