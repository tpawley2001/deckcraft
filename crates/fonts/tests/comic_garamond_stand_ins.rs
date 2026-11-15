//! Comic Sans MS and Garamond are missing on most Linux systems. Their closest open look-alikes are
//! Comic Relief (built metric-compatible with Comic Sans MS) and EB Garamond (a Garamond revival).
//! When installed, they are the stand-ins; the measured widths still come from `core_widths`.

use deckcraft_fonts::FontDb;

#[test]
fn comic_sans_substitutes_are_comic_relief_then_sans() {
    for name in ["Comic Sans MS", "comic sans ms", " Comic Sans MS ", "Comic Sans"] {
        assert_eq!(deckcraft_fonts::substitutes(name), &["Comic Relief", "Liberation Sans", "Inter"], "{name:?}");
    }
}

#[test]
fn garamond_substitutes_start_with_eb_garamond() {
    assert_eq!(deckcraft_fonts::substitutes("Garamond"), &["EB Garamond", "Merriweather", "Liberation Serif", "Georgia"]);
    assert_eq!(deckcraft_fonts::substitutes("garamond").first(), Some(&"EB Garamond"));
    assert!(deckcraft_fonts::is_serif_measured_family("Garamond"));
}

#[test]
fn neighbouring_families_are_unchanged() {
    for name in ["Georgia", "Book Antiqua", "Palatino", "Palatino Linotype", "Constantia"] {
        assert_eq!(deckcraft_fonts::substitutes(name), &["Merriweather", "Liberation Serif", "Georgia"], "{name}");
    }
    assert_eq!(deckcraft_fonts::substitutes("Verdana").first(), Some(&"DejaVu Sans"));
    assert_eq!(deckcraft_fonts::substitutes("Calibri").first(), Some(&"Carlito"));
}

#[test]
fn installed_look_alikes_are_drawn() {
    let db = FontDb::global();
    if !db.has_family("Comic Sans MS") && db.has_family("Comic Relief") {
        assert_eq!(db.document_face("Comic Sans MS", "Regular").family, "Comic Relief");
    }
    if !db.has_family("Garamond") && db.has_family("EB Garamond") {
        assert_eq!(db.document_face("Garamond", "Regular").family, "EB Garamond");
    }
}
