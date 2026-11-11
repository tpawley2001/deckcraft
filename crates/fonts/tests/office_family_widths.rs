//! Measured advance widths (1/1000 em) for Calibri Light, Cambria, Consolas, Gill Sans MT, Lucida Console
//! and Tw Cen MT. Expected values were measured from the font `Widths` arrays of PDFs PowerPoint exported.

use deckcraft_fonts::{has_measured_widths, measured_advance, measured_advance_styled};

#[test]
fn every_family_has_a_table() {
    for f in ["Calibri Light", "Cambria", "Consolas", "Gill Sans MT", "Lucida Console", "Tw Cen MT", " CALIBRI LIGHT "] {
        assert!(has_measured_widths(f), "{f}");
    }
}

#[test]
fn neighbouring_names_stay_out() {
    for f in ["Calibri", "Cambria Math", "Gill Sans", "Tw Cen MT Condensed"] {
        assert!(!has_measured_widths(f), "{f}");
    }
}

/// (family, bold, italic, char, PowerPoint's advance).
#[test]
fn styled_advances() {
    let cases: &[(&str, bool, bool, char, u16)] = &[
        ("Calibri Light", false, false, ' ', 226),
        ("Calibri Light", false, false, '/', 362),
        ("Calibri Light", false, false, 'M', 845),
        ("Calibri Light", false, false, 'x', 418),
        ("Calibri Light", false, false, 'ê', 494),
        ("Calibri Light", true, false, 'a', 471),
        ("Cambria", false, false, ' ', 220),
        ("Cambria", false, false, 'M', 815),
        ("Cambria", false, false, 'W', 921),
        ("Cambria", false, false, '0', 554),
        ("Cambria", true, false, 'T', 639),
        ("Cambria", true, false, 'a', 535),
        ("Cambria", true, false, 'o', 569),
        ("Consolas", false, false, ' ', 550),
        ("Consolas", false, false, 'M', 550),
        ("Consolas", true, false, 'a', 550),
        ("Gill Sans MT", false, false, ' ', 278),
        ("Gill Sans MT", false, false, 'T', 604),
        ("Gill Sans MT", false, false, 'a', 427),
        ("Gill Sans MT", false, true, 'e', 438),
        ("Gill Sans MT", false, true, 'o', 448),
        ("Lucida Console", false, false, 'W', 603),
        ("Lucida Console", false, false, '0', 603),
        ("Tw Cen MT", false, false, 'M', 771),
        ("Tw Cen MT", false, false, 'T', 438),
        ("Tw Cen MT", false, false, 'W', 1000),
        ("Tw Cen MT", true, false, 'e', 479),
        ("Tw Cen MT", true, false, 'o', 531),
        ("Tw Cen MT", false, true, 'a', 500),
        ("Tw Cen MT", false, true, 'e', 438),
    ];
    for &(family, bold, italic, ch, want) in cases {
        assert_eq!(measured_advance_styled(family, bold, italic, ch), Some(want), "{family} bold={bold} italic={italic} {ch:?}");
    }
}

/// Calibri Light is not Calibri: PowerPoint's '/' is 362 in Calibri Light (386 in Calibri).
#[test]
fn calibri_light_is_its_own_table() {
    assert_eq!(measured_advance("Calibri Light", false, '/'), Some(362));
    assert_eq!(measured_advance("Calibri Light", false, 'k'), Some(441));
}

/// Cambria bold differs from regular ('a' 535 bold vs regular).
#[test]
fn cambria_bold_is_its_own_table() {
    assert_eq!(measured_advance("Cambria", true, 'a'), Some(535));
    assert_ne!(measured_advance("Cambria", false, 'a'), Some(535));
    assert!(measured_advance("Cambria", false, 'a').is_some());
}
