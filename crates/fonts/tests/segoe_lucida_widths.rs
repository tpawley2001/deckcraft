//! Measured advance widths (1/1000 em) for Segoe UI, Lucida Sans, Lucida Sans Unicode, Impact and Franklin
//! Gothic Medium. Expected values were measured from the font `Widths` arrays of PDFs PowerPoint exported.

use deckcraft_fonts::{has_measured_widths, measured_advance, measured_advance_styled};

#[test]
fn every_family_has_a_table() {
    for f in ["Segoe UI", "Lucida Sans", "Lucida Sans Unicode", "Impact", "Franklin Gothic Medium", " SEGOE UI "] {
        assert!(has_measured_widths(f), "{f}");
    }
}

/// (family, bold, italic, char, PowerPoint's advance).
#[test]
fn styled_advances() {
    let cases: &[(&str, bool, bool, char, u16)] = &[
        ("Segoe UI", false, false, ' ', 274),
        ("Segoe UI", false, false, 'T', 524),
        ("Segoe UI", false, false, 'á', 509),
        ("Segoe UI", true, false, ' ', 276),
        ("Segoe UI", true, false, 'O', 758),
        ("Segoe UI", true, false, 'y', 538),
        ("Segoe UI", false, true, 'C', 639),
        ("Segoe UI", false, true, 'n', 562),
        ("Segoe UI", false, true, 'u', 558),
        ("Segoe UI", true, true, ' ', 275),
        ("Segoe UI", true, true, 'a', 593),
        ("Segoe UI", true, true, 'y', 538),
        ("Lucida Sans", false, false, ' ', 316),
        ("Lucida Sans", false, false, 'R', 632),
        ("Lucida Sans", false, false, 'z', 573),
        ("Lucida Sans", true, false, ' ', 319),
        ("Lucida Sans", true, false, 'b', 663),
        ("Lucida Sans", true, false, 'z', 591),
        ("Lucida Sans", false, true, '(', 325),
        ("Lucida Sans", false, true, 'g', 608),
        ("Lucida Sans", false, true, 'x', 543),
        ("Lucida Sans", true, true, ' ', 330),
        ("Lucida Sans", true, true, 'e', 570),
        ("Lucida Sans", true, true, 'z', 584),
        ("Lucida Sans Unicode", false, false, ' ', 316),
        ("Lucida Sans Unicode", false, false, 'N', 739),
        ("Lucida Sans Unicode", false, false, '}', 325),
        ("Impact", false, false, ' ', 176),
        ("Impact", false, false, 'N', 542),
        ("Impact", false, false, '~', 525),
        ("Franklin Gothic Medium", false, false, ' ', 250),
        ("Franklin Gothic Medium", false, false, 'O', 644),
        ("Franklin Gothic Medium", false, false, 't', 322),
    ];
    for &(family, bold, italic, ch, want) in cases {
        assert_eq!(measured_advance_styled(family, bold, italic, ch), Some(want), "{family} bold={bold} italic={italic} {ch:?}");
    }
}

/// Segoe UI italic widths differ from upright (PowerPoint: 'o' 586 upright, 535 italic).
#[test]
fn segoe_italic_is_not_upright() {
    assert_eq!(measured_advance("Segoe UI", false, 'o'), Some(586));
    assert_eq!(measured_advance_styled("Segoe UI", false, true, 'o'), Some(535));
}

/// Only the exact family names are covered.
#[test]
fn other_segoe_weights_are_not_covered() {
    assert!(!has_measured_widths("Segoe UI Light"));
    assert!(!has_measured_widths("Segoe UI Semibold"));
}
