//! Palatino and Palatino Linotype drawn by their closest-width stand-in Merriweather advance by
//! Palatino's measured widths. Bold Merriweather is wider than Palatino Bold, so its outlines are
//! narrowed by the measured sentence-width ratio; regular and italic are drawn as designed.

use super::*;
use crate::fontdb::stand_in_outline_scale;

/// (style, expected outline scale of Merriweather drawing Palatino).
const CASES: &[(&str, f64)] = &[("Regular", 1.0), ("Bold", 0.941), ("Italic", 1.0), ("Bold Italic", 0.941)];

#[test]
fn table_gives_palatino_merriweather_scales() {
    for family in ["Palatino Linotype", "Palatino", " palatino linotype ", "PALATINO"] {
        for (style, want) in CASES {
            let got = stand_in_outline_scale(family, "Merriweather", style);
            assert!((got - want).abs() < 1e-9, "{family} {style} via Merriweather: {got}, want {want}");
        }
    }
}

#[test]
fn palatino_other_stand_ins_are_drawn_as_designed() {
    for family in ["Palatino Linotype", "Palatino"] {
        for style in ["Regular", "Bold", "Italic", "Bold Italic"] {
            assert_eq!(stand_in_outline_scale(family, "Liberation Serif", style), 1.0, "{family} via Liberation Serif {style}");
        }
    }
    // Book Antiqua keeps its own row.
    assert!((stand_in_outline_scale("Book Antiqua", "Merriweather", "Bold") - 0.947).abs() < 1e-9);
}

#[test]
fn document_face_narrows_merriweather_bold_for_palatino() {
    let db = FontDb::global();
    for family in ["Palatino Linotype", "Palatino"] {
        for (style, want) in CASES {
            let doc = db.document_face(family, style);
            if !doc.family.eq_ignore_ascii_case("Merriweather") {
                continue; // Palatino or another stand-in is installed here
            }
            let own = db.face(&doc.family, &doc.style);
            let got = doc.x_scale() / own.x_scale();
            assert!((got - want).abs() < 1e-6, "{family} {style} drawn by Merriweather at x-scale {got}, want {want}");
        }
    }
}
