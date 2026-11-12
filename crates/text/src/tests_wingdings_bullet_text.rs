//! The text a Wingdings bullet stands for in exported text, and the invisible run a bullet drawn
//! as a shape carries it in.

use super::symbol::wingdings_text;

#[test]
fn wingdings_codes_map_to_powerpoints_characters() {
    let w = Some("Wingdings");
    assert_eq!(wingdings_text("l", w).as_deref(), Some("\u{26AB}"));
    assert_eq!(wingdings_text("n", w).as_deref(), Some("\u{25FC}"));
    assert_eq!(wingdings_text("v", w).as_deref(), Some("\u{2756}"));
    assert_eq!(wingdings_text("\u{A7}", w).as_deref(), Some("\u{25AA}"));
    assert_eq!(wingdings_text("\u{D8}", w).as_deref(), Some("\u{27A2}"));
    // The private-use form is the same code; the font name is matched loosely.
    assert_eq!(wingdings_text("\u{F06E}", Some(" wingdings ")).as_deref(), Some("\u{25FC}"));
}

#[test]
fn other_codes_and_fonts_keep_their_text() {
    assert_eq!(wingdings_text("q", Some("Wingdings")), None);
    assert_eq!(wingdings_text("n", Some("Wingdings 2")), None);
    assert_eq!(wingdings_text("n", Some("Arial")), None);
    assert_eq!(wingdings_text("n", None), None);
    assert_eq!(wingdings_text("nn", Some("Wingdings")), None);
    assert_eq!(wingdings_text("\u{2022}", Some("Wingdings")), None);
    assert_eq!(wingdings_text("", Some("Wingdings")), None);
}
