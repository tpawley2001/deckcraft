//! Bullets in legacy symbol fonts: Symbol uses the Adobe Symbol encoding, Wingdings its own shapes.
//! PowerPoint draws the bullet from the font at the character's low byte (U+272D in Wingdings draws
//! code 0x2D, the closed mailbox with a raised flag).

use deckcraft_text::map_symbol_bullet;

#[test]
fn symbol_font_bullets_use_the_symbol_encoding() {
    for (c, want) in [
        ("\u{f02d}", "\u{2212}"),
        ("-", "\u{2212}"),
        ("\u{f0b7}", "\u{2022}"),
        ("\u{f041}", "\u{0391}"),
        ("A", "\u{0391}"),
        ("\u{f0a7}", "\u{2663}"),
        ("1", "1"),
        ("\u{f0f0}", "\u{2022}"),
    ] {
        assert_eq!(map_symbol_bullet(c, Some("Symbol")), want, "Symbol {:?}", c);
        assert_eq!(map_symbol_bullet(c, Some("symbol")), want, "symbol {:?}", c);
    }
}

#[test]
fn wingdings_dash_code_is_the_mailbox() {
    for c in ["\u{f02d}", "-", "\u{272d}"] {
        assert_eq!(map_symbol_bullet(c, Some("Wingdings")), "\u{1F4EB}", "{:?}", c);
    }
}

#[test]
fn other_wingdings_bullets_are_unchanged() {
    for (c, want) in [
        ("§", "▪"),
        ("\u{f0a7}", "▪"),
        ("\u{f0d8}", "➢"),
        ("\u{f0fc}", "✓"),
        ("v", "❖"),
        ("q", "❑"),
        ("n", "■"),
        ("l", "●"),
        ("\u{f0a8}", "\u{25FB}"),
        ("\u{f0b7}", "•"),
    ] {
        assert_eq!(map_symbol_bullet(c, Some("Wingdings")), want, "{:?}", c);
    }
    assert_eq!(map_symbol_bullet("\u{f097}", Some("Wingdings 2")), "●");
    assert_eq!(map_symbol_bullet("\u{f07d}", Some("Wingdings 3")), "►");
    assert_eq!(map_symbol_bullet("–", Some("Arial")), "–");
    assert_eq!(map_symbol_bullet("\u{f0a7}", None), "▪");
}
