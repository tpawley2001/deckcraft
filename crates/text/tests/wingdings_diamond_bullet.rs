//! Wingdings code 0x77 is the filled square-on-point diamond PowerPoint draws for it (Unicode's
//! Wingdings mapping: U+2B25 BLACK MEDIUM DIAMOND), not the round default bullet.

use deckcraft_text::map_symbol_bullet;

const DIAMOND: &str = "\u{2B25}";

#[test]
fn wingdings_w_is_a_filled_diamond() {
    assert_eq!(map_symbol_bullet("w", Some("Wingdings")), DIAMOND);
}

#[test]
fn private_use_wingdings_w_is_a_filled_diamond() {
    assert_eq!(map_symbol_bullet("\u{f077}", Some("Wingdings")), DIAMOND);
    assert_eq!(map_symbol_bullet("\u{f077}", None), DIAMOND);
}

#[test]
fn other_wingdings_fonts_and_rows_are_unchanged() {
    assert_eq!(map_symbol_bullet("w", Some("Wingdings 2")), "\u{2778}");
    assert_eq!(map_symbol_bullet("w", Some("Wingdings 3")), "▶");
    for (code, want) in [
        ("\u{f0a7}", "▪"),
        ("\u{f0d8}", "➢"),
        ("\u{f0fc}", "✓"),
        ("\u{f076}", "❖"),
        ("\u{f071}", "❑"),
        ("\u{f06e}", "■"),
        ("\u{f06c}", "●"),
        ("\u{f0a8}", "\u{25FB}"),
        ("\u{f0b7}", "•"),
        ("\u{f02d}", "\u{1F4EB}"),
    ] {
        assert_eq!(map_symbol_bullet(code, Some("Wingdings")), want, "{code:?}");
    }
}
