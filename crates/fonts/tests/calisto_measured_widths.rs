//! Calisto MT has PowerPoint-measured widths: when it isn't installed it draws in the closer serif
//! stand-in by width, with the measured advances, instead of at the stand-in's own (wider) widths.

use deckcraft_fonts::{FontDb, MeasuredWidths, has_measured_widths, is_serif_measured_family, measured_advance};

const SERIF_STAND_INS: [&str; 2] = ["Merriweather", "Liberation Serif"];

#[test]
fn calisto_has_measured_widths() {
    assert!(has_measured_widths("Calisto MT"));
    assert!(has_measured_widths("calisto mt"));
    assert!(is_serif_measured_family("Calisto MT"));
}

#[test]
fn calisto_regular_advances_match_powerpoint() {
    for (ch, want) in [(' ', 255), (',', 281), ('W', 1042), ('a', 490), ('e', 458), ('i', 281), ('m', 844), ('n', 552), ('s', 385), ('y', 510)] {
        assert_eq!(measured_advance("Calisto MT", false, ch), Some(want), "regular {ch:?}");
    }
}

#[test]
fn calisto_bold_advances_match_powerpoint() {
    for (ch, want) in [(' ', 255), ('R', 729), ('a', 500), ('c', 448), ('e', 469)] {
        assert_eq!(measured_advance("Calisto MT", true, ch), Some(want), "bold {ch:?}");
    }
}

#[test]
fn other_unmeasured_office_serifs_stay_unmeasured() {
    for family in ["Bell MT", "Perpetua", "Lucida Bright"] {
        assert!(!has_measured_widths(family), "{family}");
    }
}

#[test]
fn missing_calisto_draws_in_a_serif_stand_in_with_measured_widths() {
    let db = FontDb::global();
    if db.has_family("Calisto MT") || !SERIF_STAND_INS.iter().any(|f| db.has_family(f)) {
        return; // installed (drawn as itself) or built without the bundled serif faces
    }
    for (style, bold) in [("Regular", false), ("Bold", true)] {
        let face = db.document_face("Calisto MT", style);
        assert!(SERIF_STAND_INS.iter().any(|s| s.eq_ignore_ascii_case(&face.family)), "{style}: drew in {}", face.family);
        assert!(MeasuredWidths::for_face("Calisto MT", bold, &face).is_some(), "{style}: measured widths apply");
    }
}
