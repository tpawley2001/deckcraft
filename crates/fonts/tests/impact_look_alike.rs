//! Impact is drawn by PowerPoint as a very heavy, condensed grotesque. When it is missing, the open
//! Impact-style face Anton is its design look-alike (like Comic Relief for Comic Sans MS); the
//! measured widths still decide the advances.

use deckcraft_fonts::{FontDb, design_look_alike};

#[test]
fn impact_looks_alike_anton() {
    for name in ["Impact", "impact", " IMPACT "] {
        assert_eq!(design_look_alike(name), Some("Anton"), "{name:?}");
    }
}

#[test]
fn existing_look_alikes_are_unchanged_by_impact() {
    assert_eq!(design_look_alike("Palatino Linotype"), Some("Domitian"));
    assert_eq!(design_look_alike("Book Antiqua"), Some("Domitian"));
    assert_eq!(design_look_alike("Comic Sans MS"), Some("Comic Relief"));
    assert_eq!(design_look_alike("Garamond"), Some("EB Garamond"));
}

#[test]
fn near_impact_families_have_no_look_alike() {
    for name in ["Arial Black", "Impact Condensed", "Haettenschweiler", "Calibri", "zzz"] {
        assert_eq!(design_look_alike(name), None, "{name:?}");
    }
}

#[test]
fn impact_substitutes_are_unchanged() {
    for name in ["Impact", "Arial Black"] {
        assert_eq!(deckcraft_fonts::substitutes(name), &["Montserrat", "Inter"], "{name}");
    }
}

#[test]
fn installed_anton_is_drawn_for_impact() {
    let db = FontDb::global();
    if !db.has_family("Impact") && db.has_family("Anton") {
        assert_eq!(db.document_face("Impact", "Regular").family, "Anton");
    }
}
