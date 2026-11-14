//! Serif families that ship with Microsoft Office (Calisto MT, Bell MT, Perpetua, Lucida Bright)
//! draw in a serif stand-in when they aren't installed, as PowerPoint draws them as serif text,
//! not in Calibri's sans twin.

use deckcraft_fonts::{FontDb, substitutes};

const FAMILIES: [&str; 4] = ["Calisto MT", "Bell MT", "Perpetua", "Lucida Bright"];
const SERIF_STAND_INS: [&str; 2] = ["Merriweather", "Liberation Serif"];

#[test]
fn office_serif_families_have_serif_substitutes_only() {
    for family in FAMILIES {
        assert_eq!(substitutes(family), &SERIF_STAND_INS, "{family}");
    }
}

#[test]
fn lookup_ignores_case_and_surrounding_spaces() {
    assert_eq!(substitutes("  Calisto MT "), &SERIF_STAND_INS);
    assert_eq!(substitutes("CALISTO MT"), &SERIF_STAND_INS);
    assert_eq!(substitutes("lucida bright"), &SERIF_STAND_INS);
}

#[test]
fn existing_mappings_are_unchanged() {
    assert_eq!(substitutes("Calibri")[0], "Carlito");
    assert_eq!(substitutes("Book Antiqua")[0], "Merriweather");
    assert_eq!(substitutes("Times New Roman")[0], "Liberation Serif");
    assert!(substitutes("Some Unknown Family").is_empty());
}

#[test]
fn missing_office_serif_families_resolve_to_a_serif_face() {
    let db = FontDb::global();
    if !SERIF_STAND_INS.iter().any(|f| db.has_family(f)) {
        return; // built without the bundled serif faces
    }
    for family in FAMILIES {
        if db.has_family(family) {
            continue; // really installed: drawn as itself
        }
        for style in ["Regular", "Bold"] {
            let face = db.document_face(family, style);
            assert!(SERIF_STAND_INS.iter().any(|s| s.eq_ignore_ascii_case(&face.family)), "{family} {style} drew in {}", face.family);
        }
    }
}
