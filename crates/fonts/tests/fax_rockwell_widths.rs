//! Measured advance widths (1/1000 em) for Lucida Fax and Rockwell. Expected values were measured from the
//! font `Widths` arrays of PDFs PowerPoint exported. Lucida Fax bold advances by its Demibold face;
//! Rockwell has distinct regular and bold tables, shared by the corresponding italic styles.

use deckcraft_fonts::{has_measured_widths, measured_advance_styled};

#[test]
fn both_families_have_a_table() {
    for f in ["Lucida Fax", "Rockwell", " lucida fax ", "ROCKWELL"] {
        assert!(has_measured_widths(f), "{f}");
    }
}

#[test]
fn neighbouring_names_stay_out() {
    for f in ["Lucida Fax Demibold", "Rockwell Condensed", "Rockwell Extra Bold", "Lucida Fax Pro"] {
        assert!(!has_measured_widths(f), "{f}");
    }
}

/// (family, bold, italic, char, PowerPoint's advance).
#[test]
fn styled_advances() {
    let cases: &[(&str, bool, bool, char, u16)] = &[
        ("Lucida Fax", false, false, ' ', 316),
        ("Lucida Fax", false, false, 'F', 563),
        ("Lucida Fax", false, false, 'm', 970),
        ("Lucida Fax", false, false, 't', 403),
        ("Lucida Fax", true, false, ' ', 332),
        ("Lucida Fax", true, false, 'M', 918),
        ("Lucida Fax", true, false, 'm', 1000),
        ("Lucida Fax", true, false, 'y', 624),
        ("Rockwell", false, false, 'D', 729),
        ("Rockwell", false, false, 'i', 292),
        ("Rockwell", false, false, 's', 458),
        ("Rockwell", false, false, 'H', 708),
        ("Rockwell", true, false, 'B', 698),
        ("Rockwell", true, true, 'o', 573),
    ];
    for &(family, bold, italic, ch, want) in cases {
        assert_eq!(measured_advance_styled(family, bold, italic, ch), Some(want), "{family} b={bold} i={italic} {ch:?}");
    }
}
