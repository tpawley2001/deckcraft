//! The text a Wingdings bullet stands for in exported text, and the invisible run a bullet drawn
//! as a shape carries it in.

use super::symbol::wingdings_text;

#[test]
fn wingdings_codes_map_to_powerpoints_characters() {
    let w = Some("Wingdings");
    assert_eq!(wingdings_text("l", w).as_deref(), Some("\u{26AB}"));
    assert_eq!(wingdings_text("n", w).as_deref(), Some("\u{25FC}"));
    assert_eq!(wingdings_text("q", w).as_deref(), Some("\u{2751}"));
    assert_eq!(wingdings_text("\u{F071}", w).as_deref(), Some("\u{2751}"));
    assert_eq!(wingdings_text("v", w).as_deref(), Some("\u{2756}"));
    assert_eq!(wingdings_text("\u{A7}", w).as_deref(), Some("\u{25AA}"));
    assert_eq!(wingdings_text("\u{D8}", w).as_deref(), Some("\u{27A2}"));
    // The private-use form is the same code; the font name is matched loosely.
    assert_eq!(wingdings_text("\u{F06E}", Some(" wingdings ")).as_deref(), Some("\u{25FC}"));
}

#[test]
fn other_codes_and_fonts_keep_their_text() {
    assert_eq!(wingdings_text("w", Some("Wingdings")), None);
    assert_eq!(wingdings_text("n", Some("Wingdings 2")), None);
    assert_eq!(wingdings_text("n", Some("Arial")), None);
    assert_eq!(wingdings_text("n", None), None);
    assert_eq!(wingdings_text("nn", Some("Wingdings")), None);
    assert_eq!(wingdings_text("\u{2022}", Some("Wingdings")), None);
    assert_eq!(wingdings_text("", Some("Wingdings")), None);
}

#[test]
fn symbol_bullets_outside_the_table_are_private_use() {
    use super::symbol::symbol_bullet_text;
    assert_eq!(symbol_bullet_text("n", Some("Wingdings"), None).as_deref(), Some("\u{25FC}"));
    assert_eq!(symbol_bullet_text("w", Some("Wingdings"), None).as_deref(), Some("\u{F077}"));
    assert_eq!(symbol_bullet_text("\u{F06F}", Some("Wingdings"), None).as_deref(), Some("\u{F06F}"));
    assert_eq!(symbol_bullet_text("l", Some(" monotype sorts "), None).as_deref(), Some("\u{F06C}"));
    assert_eq!(symbol_bullet_text("n", Some("Wingdings 2"), None).as_deref(), Some("\u{F06E}"));
    assert_eq!(symbol_bullet_text("\u{C8}", Some("Other"), Some(2)).as_deref(), Some("\u{F0C8}"));
    // Symbol bullets copy as U+F000 + code too (PowerPoint's PDFs: 0xA8 as U+F0A8, 0xD1 as U+F0D1),
    // except the round bullet 0xB7, which keeps U+2022.
    assert_eq!(symbol_bullet_text("l", Some("Symbol"), Some(2)).as_deref(), Some("\u{F06C}"));
    assert_eq!(symbol_bullet_text("\u{A8}", Some(" symbol "), None).as_deref(), Some("\u{F0A8}"));
    assert_eq!(symbol_bullet_text("\u{F0D1}", Some("Symbol"), Some(2)).as_deref(), Some("\u{F0D1}"));
    assert_eq!(symbol_bullet_text("\u{B7}", Some("Symbol"), None), None);
    assert_eq!(symbol_bullet_text("\u{F0B7}", Some("Symbol"), Some(2)), None);
    assert_eq!(symbol_bullet_text("l", Some("ZapfDingbats"), Some(2)), None);
    assert_eq!(symbol_bullet_text("-", Some("Arial"), None), None);
    assert_eq!(symbol_bullet_text("ww", Some("Wingdings"), None), None);
    assert_eq!(symbol_bullet_text("\u{10}", Some("Wingdings"), None), None);
    assert_eq!(symbol_bullet_text("\u{2022}", Some("Wingdings"), None), None);
    assert_eq!(symbol_bullet_text("", Some("Wingdings"), None), None);
}
