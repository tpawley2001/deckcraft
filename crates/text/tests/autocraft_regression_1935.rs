use deckcraft_text::map_symbol_bullet;

/// Monotype Sorts is a Zapf Dingbats clone and this fork draws it through the Adobe ZapfDingbats
/// table, where 0x6D ("m") is U+274D, the shadowed white circle.
#[test]
fn monotype_sorts_m_bullet_is_open_circle() {
    assert_eq!(map_symbol_bullet("m", Some("Monotype Sorts")), "\u{274D}");
}

#[test]
fn wingdings_eth_bullet_is_right_arrow() {
    assert_eq!(map_symbol_bullet("\u{f0}", Some("Wingdings")), "\u{21E8}");
    assert_eq!(map_symbol_bullet("\u{f0f0}", Some("Wingdings")), "\u{21E8}");
}
