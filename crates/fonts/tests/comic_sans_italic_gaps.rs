//! PowerPoint's Comic Sans MS advances for three characters its italic and bold-italic PDF exports
//! use (1/1000 em). Comic Sans MS italic reads the upright tables (PowerPoint's italic widths equal
//! the upright ones), so the characters belong in the regular and bold tables.

use deckcraft_fonts::{measured_advance, measured_advance_styled};

#[test]
fn regular_and_italic_read_the_new_regular_entries() {
    for italic in [false, true] {
        assert_eq!(measured_advance_styled("Comic Sans MS", false, italic, '\u{00e9}'), Some(548));
        assert_eq!(measured_advance_styled("Comic Sans MS", false, italic, '\u{00ef}'), Some(280));
    }
}

#[test]
fn bold_and_bold_italic_read_the_new_bold_entry() {
    for italic in [false, true] {
        assert_eq!(measured_advance_styled("Comic Sans MS", true, italic, '@'), Some(931));
    }
}

#[test]
fn existing_entries_unchanged() {
    assert_eq!(measured_advance("Comic Sans MS", false, '\u{005c}'), Some(550));
    assert_eq!(measured_advance("Comic Sans MS", true, '\u{002a}'), Some(530));
}
