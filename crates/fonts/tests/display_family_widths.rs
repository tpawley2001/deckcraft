//! Measured advance widths (1/1000 em) for Lucida Sans Typewriter, Elephant, Franklin Gothic Book,
//! Copperplate Gothic Bold, Broadway, Mistral, Stencil, Haettenschweiler and Century. Expected values were
//! measured from the font `Widths` arrays of PDFs PowerPoint exported. PowerPoint only embedded the regular
//! face of each, so every style advances by the same table.

use deckcraft_fonts::{has_measured_widths, measured_advance_styled};

const FAMILIES: [&str; 9] = [
    "Lucida Sans Typewriter",
    "Elephant",
    "Franklin Gothic Book",
    "Copperplate Gothic Bold",
    "Broadway",
    "Mistral",
    "Stencil",
    "Haettenschweiler",
    "Century",
];

#[test]
fn every_family_has_a_table() {
    for f in FAMILIES {
        assert!(has_measured_widths(f), "{f}");
    }
    assert!(has_measured_widths(" franklin gothic book "));
}

#[test]
fn neighbouring_names_stay_out() {
    for f in ["Copperplate Gothic Light", "Franklin Gothic Demi", "Lucida Sans Typewriter Bold", "Century Gothic Light", "Elephant Pro"] {
        assert!(!has_measured_widths(f), "{f}");
    }
}

/// (family, bold, italic, char, PowerPoint's advance).
#[test]
fn styled_advances() {
    let cases: &[(&str, bool, bool, char, u16)] = &[
        ("Lucida Sans Typewriter", false, false, ' ', 603),
        ("Lucida Sans Typewriter", false, false, 'E', 603),
        ("Lucida Sans Typewriter", false, false, 'e', 603),
        ("Lucida Sans Typewriter", false, false, 'z', 603),
        ("Elephant", false, false, ' ', 250),
        ("Elephant", false, false, 'V', 745),
        ("Elephant", false, false, 'm', 946),
        ("Elephant", false, false, 'y', 503),
        ("Franklin Gothic Book", false, false, ' ', 250),
        ("Franklin Gothic Book", false, false, 'd', 539),
        ("Franklin Gothic Book", false, false, 'o', 520),
        ("Franklin Gothic Book", false, false, 'z', 423),
        ("Copperplate Gothic Bold", false, false, ' ', 250),
        ("Copperplate Gothic Bold", false, false, 'S', 720),
        ("Copperplate Gothic Bold", false, false, 'n', 744),
        ("Copperplate Gothic Bold", false, false, 'y', 599),
        ("Broadway", false, false, ' ', 250),
        ("Broadway", false, false, '4', 646),
        ("Broadway", false, false, ']', 365),
        ("Broadway", false, false, 'x', 712),
        ("Mistral", false, false, ' ', 250),
        ("Mistral", false, false, 'M', 594),
        ("Mistral", false, false, 'i', 279),
        ("Mistral", false, false, 'r', 326),
        ("Stencil", false, false, ' ', 250),
        ("Stencil", false, false, 'R', 699),
        ("Stencil", false, false, 'o', 634),
        ("Stencil", false, false, 'x', 608),
        ("Haettenschweiler", false, false, '/', 334),
        ("Haettenschweiler", false, false, 'I', 182),
        ("Haettenschweiler", false, false, 'P', 379),
        ("Haettenschweiler", false, false, 'U', 391),
        ("Century", false, false, ' ', 278),
        ("Century", false, false, 'a', 556),
        ("Century", false, false, 'o', 500),
        ("Century", false, false, 'y', 537),
        ("Lucida Sans Typewriter", true, false, 'z', 603),
        ("Lucida Sans Typewriter", true, true, 'z', 603),
        ("Elephant", true, false, 'y', 503),
        ("Elephant", true, true, 'y', 503),
        ("Franklin Gothic Book", true, false, 'z', 423),
        ("Franklin Gothic Book", true, true, 'z', 423),
        ("Copperplate Gothic Bold", true, false, 'y', 599),
        ("Copperplate Gothic Bold", true, true, 'y', 599),
        ("Broadway", true, false, 'x', 712),
        ("Broadway", true, true, 'x', 712),
        ("Mistral", true, false, 'r', 326),
        ("Mistral", true, true, 'r', 326),
        ("Stencil", true, false, 'x', 608),
        ("Stencil", true, true, 'x', 608),
        ("Haettenschweiler", true, false, 'U', 391),
        ("Haettenschweiler", true, true, 'U', 391),
        ("Century", true, false, 'y', 537),
        ("Century", true, true, 'y', 537),
    ];
    for &(family, bold, italic, ch, want) in cases {
        assert_eq!(measured_advance_styled(family, bold, italic, ch), Some(want), "{family} bold={bold} italic={italic} {ch:?}");
    }
}

/// Existing neighbours keep their own tables: Franklin Gothic Medium is not Franklin Gothic Book.
#[test]
fn existing_families_unchanged() {
    assert!(has_measured_widths("Franklin Gothic Medium"));
    assert!(has_measured_widths("Century Gothic"));
    assert!(has_measured_widths("Century Schoolbook"));
}
