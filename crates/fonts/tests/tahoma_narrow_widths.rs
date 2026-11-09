//! Tahoma and Arial Narrow advance widths as PowerPoint lays them out (1/1000 em), measured from
//! the font `Widths` arrays of PDFs PowerPoint exported. Used when the fonts are not installed.

use deckcraft_fonts::{FontDb, MeasuredWidths, has_measured_widths, measured_advance};

#[test]
fn both_families_have_measured_tables() {
    assert!(has_measured_widths("Tahoma"));
    assert!(has_measured_widths("arial narrow"));
}

#[test]
fn advances_match_powerpoint() {
    let cases = [
        ("Tahoma", false, [(' ', 313), ('W', 902), ('i', 229), ('m', 840), ('0', 546), ('e', 526)]),
        ("Tahoma", true, [(' ', 293), ('W', 1028), ('i', 302), ('m', 954), ('0', 637), ('e', 594)]),
        ("Arial Narrow", false, [(' ', 228), ('W', 774), ('i', 182), ('m', 683), ('0', 456), ('e', 456)]),
        ("Arial Narrow", true, [(' ', 228), ('W', 774), ('i', 228), ('m', 729), ('0', 456), ('e', 456)]),
    ];
    for (family, bold, rows) in cases {
        for (ch, w) in rows {
            assert_eq!(measured_advance(family, bold, ch), Some(w), "{family} bold={bold} {ch:?}");
        }
    }
    assert_eq!(measured_advance("Tahoma", false, 'é'), Some(526));
    assert_eq!(measured_advance("Arial Narrow", false, 'é'), None);
}

#[test]
fn string_widths_sum_to_powerpoints() {
    let sum = |family: &str, bold: bool| -> u32 {
        "Quarterly Report 2003".chars().map(|c| u32::from(measured_advance(family, bold, c).unwrap_or_else(|| panic!("{family} {c:?}")))).sum()
    };
    assert_eq!(sum("Tahoma", false), 9845);
    assert_eq!(sum("Tahoma", true), 11315);
    assert_eq!(sum("Arial Narrow", false), 8113);
    assert_eq!(sum("Arial Narrow", true), 8568);
}

#[test]
fn substitute_faces_advance_by_the_table() {
    for (family, w) in [("Tahoma", 902.0), ("Arial Narrow", 774.0)] {
        let face = FontDb::global().document_face(family, "Regular");
        let Some(m) = MeasuredWidths::for_face(family, false, &face) else {
            continue; // installed: its own advances are right
        };
        let upem = if face.upem.is_finite() && face.upem > 0.0 { face.upem } else { 1000.0 };
        assert!((m.advance('W', 0.0) - w / 1000.0 * upem).abs() < 1e-9, "{family}");
    }
}
