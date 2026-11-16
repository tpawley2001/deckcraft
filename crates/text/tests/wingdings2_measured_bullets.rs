//! Wingdings 2 bullet codes measured against PowerPoint's PDF output: 0xAE is an outlined diamond
//! with a solid diamond inside, 0xBE a solid square, 0xBF a solid diamond.

use deckcraft_text::map_symbol_bullet;

const MEASURED: [(u32, &str); 3] = [(0xae, "\u{25C8}"), (0xbe, "\u{25A0}"), (0xbf, "\u{25C6}")];

#[test]
fn measured_wingdings2_codes_draw_powerpoints_shapes() {
    for (code, want) in MEASURED {
        for c in [code, 0xf000 | code] {
            let s = char::from_u32(c).map(String::from).unwrap_or_default();
            assert_eq!(map_symbol_bullet(&s, Some("Wingdings 2")), want, "Wingdings 2 U+{c:04X}");
        }
    }
}

#[test]
fn unmeasured_neighbours_keep_the_hollow_circle() {
    for code in [0xb7u32, 0xbd, 0xf0b7, 0xf0bd] {
        let s = char::from_u32(code).map(String::from).unwrap_or_default();
        assert_eq!(map_symbol_bullet(&s, Some("Wingdings 2")), "\u{25CB}", "Wingdings 2 U+{code:04X}");
    }
}
