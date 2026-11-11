//! Measured advance widths (1/1000 em) for Berlin Sans FB, Tempus Sans ITC, Footlight MT Light,
//! Lucida Handwriting, Felix Titling and Century Schoolbook, read from the font `Widths` arrays of
//! PDFs PowerPoint exported.

use deckcraft_fonts::{has_measured_widths, measured_advance};

#[test]
fn every_family_has_a_table() {
    for f in
        ["Berlin Sans FB", "Tempus Sans ITC", "Footlight MT Light", "Lucida Handwriting", "Felix Titling", "Century Schoolbook", " TEMPUS SANS ITC "]
    {
        assert!(has_measured_widths(f), "{f}");
    }
}

#[test]
fn neighbouring_names_stay_out() {
    for f in ["Century Schoolbook Bold", "Berlin Sans FB Demi", "Footlight MT", "Lucida Handwriting Italic"] {
        assert!(!has_measured_widths(f), "{f}");
    }
}

/// (family, bold, char, PowerPoint's advance).
#[test]
fn advances() {
    let cases: &[(&str, bool, char, u16)] = &[
        ("Berlin Sans FB", false, 'M', 790),
        ("Berlin Sans FB", false, 'W', 892),
        ("Berlin Sans FB", false, 'a', 554),
        ("Berlin Sans FB", false, ' ', 250),
        ("Berlin Sans FB", true, 'a', 623),
        ("Berlin Sans FB", true, 'e', 540),
        ("Tempus Sans ITC", false, 'M', 895),
        ("Tempus Sans ITC", false, 'W', 997),
        ("Tempus Sans ITC", false, 'a', 436),
        ("Tempus Sans ITC", false, 'e', 457),
        ("Tempus Sans ITC", false, ' ', 255),
        ("Footlight MT Light", false, 'M', 885),
        ("Footlight MT Light", false, 'W', 969),
        ("Footlight MT Light", false, 'a', 469),
        ("Footlight MT Light", false, 'e', 438),
        ("Lucida Handwriting", false, 'a', 792),
        ("Lucida Handwriting", false, 'e', 585),
        ("Lucida Handwriting", false, ' ', 337),
        ("Felix Titling", false, 'A', 688),
        ("Felix Titling", false, 'E', 542),
        ("Felix Titling", false, 'M', 885),
        ("Felix Titling", false, 'T', 604),
        ("Century Schoolbook", true, 'a', 611),
        ("Century Schoolbook", true, 'e', 574),
    ];
    for &(family, bold, ch, want) in cases {
        assert_eq!(measured_advance(family, bold, ch), Some(want), "{family} bold={bold} {ch:?}");
    }
}
