//! Verdana advance widths as PowerPoint lays them out (1/1000 em), measured from the font `Widths`
//! arrays of PDFs PowerPoint exported. Used when Verdana itself is not installed.

use deckcraft_fonts::{FontDb, MeasuredWidths, has_measured_widths, measured_advance};

#[test]
fn verdana_has_a_measured_table() {
    assert!(has_measured_widths("Verdana"));
    assert!(has_measured_widths("verdana"));
    assert!(has_measured_widths(" Verdana "));
}

#[test]
fn verdana_regular_advances() {
    let cases = [(' ', 352), ('W', 989), ('i', 272), ('m', 973), ('0', 636), ('%', 1076), ('\'', 269), ('©', 1000), ('®', 1000)];
    for (ch, w) in cases {
        assert_eq!(measured_advance("Verdana", false, ch), Some(w), "regular {ch:?}");
    }
}

#[test]
fn verdana_bold_advances() {
    let cases = [(' ', 342), ('W', 1128), ('i', 342), ('m', 1058), ('0', 711), ('%', 1272), ('®', 964)];
    for (ch, w) in cases {
        assert_eq!(measured_advance("Verdana", true, ch), Some(w), "bold {ch:?}");
    }
}

#[test]
fn unmeasured_characters_have_no_entry() {
    assert_eq!(measured_advance("Verdana", false, 'é'), None);
    assert_eq!(measured_advance("Verdana", true, '!'), Some(402));
    assert_eq!(measured_advance("Verdana", true, 'é'), None);
}

#[test]
fn string_widths_sum_to_powerpoints() {
    let sum =
        |bold: bool, s: &str| -> u32 { s.chars().map(|c| u32::from(measured_advance("Verdana", bold, c).unwrap_or_else(|| panic!("{c:?}")))).sum() };
    assert_eq!(sum(false, "Quarterly Report 2003"), 11319);
    assert_eq!(sum(true, "Quarterly Report 2003"), 12650);
}

#[test]
fn substitute_face_advances_by_the_table() {
    let face = FontDb::global().document_face("Verdana", "Regular");
    let Some(m) = MeasuredWidths::for_face("Verdana", false, &face) else {
        // Verdana itself is installed: its own advances are right.
        return;
    };
    let upem = if face.upem.is_finite() && face.upem > 0.0 { face.upem } else { 1000.0 };
    assert!((m.advance('W', 0.0) - 989.0 / 1000.0 * upem).abs() < 1e-9);
    assert!(m.has('a'));
}
