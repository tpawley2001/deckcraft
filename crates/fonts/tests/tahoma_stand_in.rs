//! Tahoma is a Windows core font, so PowerPoint always draws it as itself. Without it DeckCraft
//! draws Tahoma text with DejaVu Sans condensed to Tahoma's widths (see
//! `tahoma_dejavu_condensed.rs`), or, without DejaVu Sans, with Liberation Sans, whose advance
//! widths are within ~1.5 % of Tahoma's, instead of the ~7 % narrower Calibri fallback. Widths measured from PowerPoint's PDF export of
//! 32 pt Tahoma Regular body text.

use deckcraft_fonts::FontDb;

/// Sum of the drawn advance widths of `text` in points (times the face's x_scale; no kerning, as
/// PowerPoint draws by default).
fn width_pt(family: &str, style: &str, size: f64, text: &str) -> f64 {
    let f = FontDb::global().document_face(family, style);
    text.chars().map(|c| f.advance(f.glyph_for(c))).sum::<f64>() * f.x_scale() * size / f.units_per_em()
}

#[test]
fn tahoma_text_has_powerpoints_width() {
    if FontDb::global().has_family("Tahoma") {
        return; // drawn as itself
    }
    for (text, ppt) in [("29% of slides created in a typical", 469.64), ("percentage", 157.82), ("recent years, more people are using", 510.49)] {
        let w = width_pt("Tahoma", "Regular", 32.0, text);
        assert!((w / ppt - 1.0).abs() <= 0.02, "{text:?} at 32 pt Tahoma: {w:.2} pt, PowerPoint {ppt} pt");
    }
}

#[test]
fn missing_tahoma_is_drawn_with_liberation_sans() {
    let db = FontDb::global();
    if db.has_family("Tahoma") || db.has_family("DejaVu Sans") {
        return; // drawn as itself, or as condensed DejaVu Sans
    }
    for style in ["Regular", "Bold", "Italic", "Bold Italic"] {
        for name in ["Tahoma", "tahoma", "TAHOMA"] {
            assert_eq!(db.document_face(name, style).family, db.face("Liberation Sans", style).family, "{name} {style}");
        }
    }
}

#[test]
fn tahoma_substitutes_start_with_dejavu_sans() {
    assert_eq!(deckcraft_fonts::substitutes("Tahoma").first(), Some(&"DejaVu Sans"));
}

#[test]
fn unmeasured_neighbours_are_unchanged() {
    // A family without measured widths keeps the Calibri fallback (measured ones such as Verdana
    // take the closest-width stand-in, see `measured_stand_in.rs`); Segoe UI keeps its Inter
    // substitute list.
    let db = FontDb::global();
    assert!(!deckcraft_fonts::has_measured_widths("Rockwell Extra Bold"));
    if !db.has_family("Rockwell Extra Bold") {
        assert_eq!(db.document_face("Rockwell Extra Bold", "Regular").family, db.face(deckcraft_fonts::MISSING_FONT_FAMILY, "Regular").family);
    }
    assert_eq!(deckcraft_fonts::substitutes("Segoe UI").first(), Some(&"Inter"));
}

#[test]
fn liberation_sans_is_within_two_percent_of_tahoma() {
    // The stand-in itself: guards the choice of Liberation Sans against PowerPoint's measured widths.
    let f = FontDb::global().face("Liberation Sans", "Regular");
    for (text, ppt) in [("29% of slides created in a typical", 469.64), ("percentage", 157.82), ("recent years, more people are using", 510.49)] {
        let w = text.chars().map(|c| f.advance(f.glyph_for(c))).sum::<f64>() * 32.0 / f.units_per_em();
        assert!((w / ppt - 1.0).abs() <= 0.02, "{text:?} at 32 pt Liberation Sans: {w:.2} pt, PowerPoint {ppt} pt");
    }
}
