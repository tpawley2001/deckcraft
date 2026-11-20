//! A missing family with measured widths asked for in Bold Italic is drawn in a face that is both
//! bold and italic, as PowerPoint draws it (its PDF exports embed the families' BoldItalic faces).
//! The closest-width stand-in used to resolve "Bold Italic" to a regular-weight italic face when
//! the closest family has no bold italic (Merriweather, Poppins): bold italic titles came out light.

use deckcraft_fonts::FontDb;

const FAMILIES: &[&str] = &[
    "Georgia",
    "Book Antiqua",
    "Bookman Old Style",
    "Palatino Linotype",
    "Century Schoolbook",
    "Century Gothic",
    "Trebuchet MS",
    "Lucida Sans Unicode",
];

#[test]
fn bold_italic_stand_ins_are_bold_and_italic() {
    let db = FontDb::global();
    for family in FAMILIES {
        if db.has_family(family) {
            continue; // installed: drawn in itself
        }
        let face = db.document_face(family, "Bold Italic");
        assert!(
            face.weight >= 600.0 && face.italic,
            "{family} Bold Italic: stand-in {} {} weight {} italic {}",
            face.family,
            face.style,
            face.weight,
            face.italic
        );
    }
}

#[test]
fn bold_and_italic_alone_are_unchanged() {
    let db = FontDb::global();
    for family in FAMILIES {
        if db.has_family(family) {
            continue;
        }
        let bold = db.document_face(family, "Bold");
        assert!(bold.weight >= 600.0 && !bold.italic, "{family} Bold: {} {}", bold.family, bold.style);
        let italic = db.document_face(family, "Italic");
        assert!(italic.weight < 600.0 && italic.italic, "{family} Italic: {} {}", italic.family, italic.style);
    }
}
