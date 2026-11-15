//! Palatino Linotype, Palatino and Book Antiqua share one design, which PowerPoint draws with
//! Palatino Linotype. When missing, the open Palatino revival Domitian is their design look-alike
//! (like Comic Relief for Comic Sans MS); the measured widths still decide the advances.

use deckcraft_fonts::{FontDb, design_look_alike};

#[test]
fn palatino_family_looks_alike_domitian() {
    for name in ["Palatino Linotype", "palatino linotype", " Palatino Linotype ", "Palatino", "PALATINO", "Book Antiqua", "book antiqua"] {
        assert_eq!(design_look_alike(name), Some("Domitian"), "{name:?}");
    }
}

#[test]
fn existing_look_alikes_are_unchanged() {
    assert_eq!(design_look_alike("Comic Sans MS"), Some("Comic Relief"));
    assert_eq!(design_look_alike("Comic Sans"), Some("Comic Relief"));
    assert_eq!(design_look_alike("Garamond"), Some("EB Garamond"));
    assert_eq!(design_look_alike("Monotype Corsiva"), Some("EB Garamond"));
}

#[test]
fn other_families_have_no_look_alike() {
    for name in ["Georgia", "Constantia", "Calibri", "Palatino Sans", "zzz"] {
        assert_eq!(design_look_alike(name), None, "{name:?}");
    }
}

#[test]
fn palatino_substitutes_are_unchanged() {
    for name in ["Book Antiqua", "Palatino", "Palatino Linotype"] {
        assert_eq!(deckcraft_fonts::substitutes(name), &["Merriweather", "Liberation Serif", "Georgia"], "{name}");
    }
}

#[test]
fn installed_domitian_is_drawn_for_book_antiqua() {
    let db = FontDb::global();
    if !db.has_family("Book Antiqua") && db.has_family("Domitian") {
        assert_eq!(db.document_face("Book Antiqua", "Italic").family, "Domitian");
        assert_eq!(db.document_face("Palatino Linotype", "Bold").family, "Domitian");
    }
}
