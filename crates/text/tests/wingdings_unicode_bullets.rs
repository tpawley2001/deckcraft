//! Wingdings bullet codes with no measured mapping draw their standard Unicode equivalent (the
//! Wingdings compatibility characters added in Unicode 7.0/13.0), not the round default bullet.
//! Codes already mapped from PowerPoint's own PDFs keep their mapping.

use deckcraft_text::map_symbol_bullet;

/// Both the plain (U+00xx) and the private-use (U+F0xx) form of `code`.
fn forms(code: u32) -> [String; 2] {
    [char::from_u32(code).unwrap().to_string(), char::from_u32(0xF000 + code).unwrap().to_string()]
}

fn expect(code: u32, want: u32) {
    let want = char::from_u32(want).unwrap().to_string();
    for c in forms(code) {
        assert_eq!(map_symbol_bullet(&c, Some("Wingdings")), want, "Wingdings {code:#04x}");
    }
}

#[test]
fn unmapped_codes_draw_their_unicode_symbol() {
    for (code, want) in [
        (0x53, 0x1F322), // droplet
        (0x54, 0x2744),  // snowflake
        (0x4A, 0x263A),  // smiling face
        (0x46, 0x261E),  // pointing hand
        (0xAB, 0x2605),  // black star
        (0xF0, 0x21E8),  // white right arrow
        (0xFE, 0x1F5F9), // ballot box with check
        (0x81, 0x2780),  // circled digit one
    ] {
        expect(code, want);
    }
}

#[test]
fn measured_mappings_are_unchanged() {
    for (code, want) in [(0xD8, 0x27A2), (0x77, 0x2B25), (0xA8, 0x25FB), (0x6C, 0x25CF), (0xA7, 0x25AA), (0xB7, 0x2022)] {
        expect(code, want);
    }
}

#[test]
fn codes_without_an_equivalent_stay_a_dot() {
    expect(0xFF, 0x2022);
}

#[test]
fn other_symbol_fonts_are_untouched() {
    assert_eq!(map_symbol_bullet("\u{f053}", Some("Wingdings 3")), "▶");
    assert_eq!(map_symbol_bullet("\u{f053}", Some("Webdings")), "•");
}
