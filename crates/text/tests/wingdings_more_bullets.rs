//! Wingdings bullet codes PowerPoint draws as diamonds, arrows, a star and hollow squares. Each
//! character is what PowerPoint's own PDF export draws for the code (its embedded Wingdings
//! subset's ToUnicode, or the glyph's visible outline), not the round default bullet.

use deckcraft_text::map_symbol_bullet;

/// Both the plain (U+00xx) and the private-use (U+F0xx) form of `code`.
fn forms(code: u32) -> [String; 2] {
    [char::from_u32(code).unwrap().to_string(), char::from_u32(0xF000 + code).unwrap().to_string()]
}

#[test]
fn wingdings_diamonds_arrows_and_star() {
    for (code, want) in [(0x75, "\u{25C6}"), (0xE0, "\u{2192}"), (0xE8, "\u{2794}"), (0xAC, "\u{2736}")] {
        for c in forms(code) {
            assert_eq!(map_symbol_bullet(&c, Some("Wingdings")), want, "Wingdings {code:#x}");
        }
        assert_eq!(map_symbol_bullet(&forms(code)[1], None), want, "unnamed font {code:#x}");
    }
}

#[test]
fn wingdings_lozenge_is_a_filled_diamond() {
    for c in forms(0x74) {
        let got = map_symbol_bullet(&c, Some("Wingdings"));
        assert!(got == "\u{29EB}" || got == "\u{25C6}", "Wingdings 0x74 drew {got:?}");
    }
}

#[test]
fn wingdings_6f_and_70_are_hollow_squares() {
    for code in [0x6F, 0x70] {
        for c in forms(code) {
            assert_eq!(map_symbol_bullet(&c, Some("Wingdings")), "\u{25A1}", "Wingdings {code:#x}");
        }
    }
}

#[test]
fn wingdings_2_and_3_tables_are_unchanged() {
    assert_eq!(map_symbol_bullet("\u{f075}", Some("Wingdings 3")), "►");
    assert_eq!(map_symbol_bullet("\u{f074}", Some("Wingdings 3")), "◄");
    assert_eq!(map_symbol_bullet("\u{f0e0}", Some("Wingdings 2")), "•");
    assert_eq!(map_symbol_bullet("u", Some("Arial")), "u");
}
