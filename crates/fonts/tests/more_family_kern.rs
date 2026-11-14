//! Pair kerning PowerPoint applies to Tahoma, Verdana, Century Gothic and Trebuchet MS (1/1000 em, measured from
//! the `TJ` adjustments of PowerPoint's PDF export).

use deckcraft_fonts::{FontDb, MeasuredWidths};

fn kern(family: &str, bold: bool, italic: bool, a: char, b: char) -> i32 {
    let style = match (bold, italic) {
        (false, false) => "Regular",
        (true, false) => "Bold",
        (false, true) => "Italic",
        (true, true) => "Bold Italic",
    };
    let face = FontDb::global().document_face(family, style);
    let m = MeasuredWidths::for_face_styled(family, bold, italic, &face).unwrap_or_else(|| panic!("{family} {style} has no measured widths"));
    let upem = if face.upem.is_finite() && face.upem > 0.0 { face.upem } else { 1000.0 };
    (m.kern(a, b) / upem * 1000.0).round() as i32
}

#[test]
fn measured_pairs() {
    let cases = [
        ("Tahoma", false, false, 'A', 'T', -56),
        ("Tahoma", false, false, 'F', 'a', -46),
        ("Tahoma", true, false, 'A', 'T', 0),
        ("Verdana", false, false, 'A', 'T', -62),
        ("Verdana", false, false, 'F', 'A', -50),
        ("Century Gothic", false, false, 'W', 'e', -32),
        ("Century Gothic", false, false, 'i', 't', 9),
        ("Trebuchet MS", false, false, 'P', 'A', -109),
        ("Trebuchet MS", true, false, 'T', 'a', -111),
        ("Trebuchet MS", false, true, 'P', 'A', 0),
    ];
    for (family, bold, italic, a, b, k) in cases {
        assert_eq!(kern(family, bold, italic, a, b), k, "{family} bold={bold} italic={italic} {a}{b}");
    }
}

#[test]
fn earlier_tables_are_unchanged() {
    assert_eq!(kern("Garamond", false, false, 'T', 'o'), -76);
    assert_eq!(kern("Arial Black", false, false, 'T', 'a'), -52);
}
