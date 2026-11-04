//! Wingdings code 0xA8 is the white medium square (U+25FB) PowerPoint draws as a hollow square
//! bullet, not a filled diamond.

use deckcraft_text::map_symbol_bullet;

const HOLLOW_SQUARE: &str = "\u{25FB}";

#[test]
fn private_use_wingdings_a8_is_a_hollow_square() {
    assert_eq!(map_symbol_bullet("\u{f0a8}", Some("Wingdings")), HOLLOW_SQUARE);
}

#[test]
fn unnamed_font_private_use_a8_is_a_hollow_square() {
    assert_eq!(map_symbol_bullet("\u{f0a8}", None), HOLLOW_SQUARE);
}

#[test]
fn wingdings_2_and_3_a8_are_unchanged() {
    assert_eq!(map_symbol_bullet("\u{f0a8}", Some("Wingdings 2")), "\u{2022}");
    assert_eq!(map_symbol_bullet("\u{f0a8}", Some("Wingdings 3")), "\u{25B6}");
}
