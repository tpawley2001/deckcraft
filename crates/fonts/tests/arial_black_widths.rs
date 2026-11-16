//! Arial Black advance widths as PowerPoint lays them out (1/1000 em), measured from the font
//! `Widths` arrays of PDFs PowerPoint exported. Used when Arial Black itself is not installed.

use deckcraft_fonts::{FontDb, MeasuredWidths, has_measured_widths, measured_advance};

#[test]
fn arial_black_has_a_measured_table() {
    assert!(has_measured_widths("Arial Black"));
    assert!(has_measured_widths("arial black"));
}

#[test]
fn arial_black_advances() {
    let cases = [(' ', 333), ('W', 1000), ('i', 333), ('A', 778), ('m', 1000), ('0', 667), ('%', 1000), ('!', 333), ('é', 667), ('®', 800)];
    for (ch, w) in cases {
        assert_eq!(measured_advance("Arial Black", false, ch), Some(w), "regular {ch:?}");
        assert_eq!(measured_advance("Arial Black", true, ch), Some(w), "bold {ch:?}");
    }
}

#[test]
fn measured_punctuation_and_unmeasured_characters() {
    assert_eq!(measured_advance("Arial Black", false, '&'), Some(889));
    assert_eq!(measured_advance("Arial Black", false, '\''), Some(278));
    // These accented letters still have no measured advances.
    assert_eq!(measured_advance("Arial Black", false, 'ø'), None);
    assert_eq!(measured_advance("Arial Black", false, 'å'), None);
}

#[test]
fn title_width_sums_to_powerpoints() {
    let sum: u32 = "Work-Life Advisor".chars().map(|c| u32::from(measured_advance("Arial Black", false, c).unwrap_or_else(|| panic!("{c:?}")))).sum();
    assert_eq!(sum, 9611);
}

#[test]
fn substitute_face_advances_by_the_table() {
    let face = FontDb::global().document_face("Arial Black", "Regular");
    let Some(m) = MeasuredWidths::for_face("Arial Black", false, &face) else {
        // Arial Black itself is installed: its own advances are right.
        return;
    };
    let upem = if face.upem.is_finite() && face.upem > 0.0 { face.upem } else { 1000.0 };
    assert!((m.advance('W', 0.0) - upem).abs() < 1e-9);
    assert!(m.has('a'));
}
