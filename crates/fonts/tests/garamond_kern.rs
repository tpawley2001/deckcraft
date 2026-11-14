//! Garamond pair kerning as PowerPoint applies it (1/1000 em, measured from the `TJ` adjustments of
//! PowerPoint's PDF export): regular and bold have their own pairs, italic is not kerned.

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
fn garamond_regular_pairs() {
    for (a, b, k) in [('T', 'o', -76), ('W', 'e', -83), ('g', 'e', 16), ('o', 'v', -12), ('T', 'x', 0)] {
        assert_eq!(kern("Garamond", false, false, a, b), k, "regular {a}{b}");
    }
}

#[test]
fn garamond_bold_pairs() {
    for (a, b, k) in [('T', 'o', -93), ('T', 'a', -83), ('r', 'm', 40)] {
        assert_eq!(kern("Garamond", true, false, a, b), k, "bold {a}{b}");
    }
}

#[test]
fn garamond_italic_is_not_kerned() {
    assert_eq!(kern("Garamond", false, true, 'T', 'o'), 0);
    assert_eq!(kern("Garamond", true, true, 'T', 'o'), 0);
}

#[test]
fn arial_black_kerning_is_unchanged() {
    assert_eq!(kern("Arial Black", false, false, 'T', 'a'), -52);
    assert_eq!(kern("Arial Black", true, false, 'T', 'a'), -52);
}
