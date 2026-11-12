//! Verdana is missing on most Linux systems. DejaVu Sans (the Bitstream Vera design) is its
//! closest-width look-alike: its advances are within ~1.1 % of PowerPoint's measured Verdana
//! widths, where Inter is far narrower and its glyphs look small and letter-spaced in Verdana's
//! cells. When DejaVu Sans is installed it is the stand-in.

use deckcraft_fonts::FontDb;

#[test]
fn verdana_substitutes_start_with_dejavu_sans() {
    assert_eq!(deckcraft_fonts::substitutes("Verdana").first(), Some(&"DejaVu Sans"));
    assert_eq!(deckcraft_fonts::substitutes("verdana").first(), Some(&"DejaVu Sans"));
    // Its old neighbours keep Inter first.
    assert_eq!(deckcraft_fonts::substitutes("Segoe UI").first(), Some(&"Inter"));
    assert_eq!(deckcraft_fonts::substitutes("Aptos").first(), Some(&"Inter"));
}

#[test]
fn missing_verdana_is_drawn_with_installed_dejavu_sans() {
    let db = FontDb::global();
    if db.has_family("Verdana") || !db.has_family("DejaVu Sans") {
        return; // drawn as itself, or no DejaVu Sans on this system
    }
    for style in ["Regular", "Bold"] {
        assert_eq!(db.document_face("Verdana", style).family, "DejaVu Sans", "Verdana {style}");
    }
}
