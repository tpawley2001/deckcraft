//! A missing Tahoma is drawn as DejaVu Sans (the Vera/Verdana design Tahoma is the narrow sibling
//! of) condensed in x to Tahoma's widths: 0.88 for regular, 0.89 for bold. The scales are the
//! measured Tahoma advances (PowerPoint's PDF export, `core_widths.rs`) over DejaVu Sans' advances
//! for real sentences; both lie within 1.5 % of every sentence below.

use deckcraft_fonts::FontDb;

fn applies(db: &FontDb) -> bool {
    !db.has_family("Tahoma") && db.has_family("DejaVu Sans")
}

#[test]
fn missing_tahoma_is_condensed_dejavu_sans() {
    let db = FontDb::global();
    if !applies(db) {
        return;
    }
    for family in ["Tahoma", "TAHOMA", "tahoma"] {
        for (style, scale) in [("Regular", 0.88), ("Bold", 0.89), ("Italic", 0.88), ("Bold Italic", 0.89)] {
            let face = db.document_face(family, style);
            assert_eq!(face.family, "DejaVu Sans", "{family} {style}");
            assert!((face.x_scale() - scale).abs() < 1e-9, "{family} {style}: x_scale {}", face.x_scale());
            assert_eq!(face.weight >= 600.0, style.contains("Bold"), "{family} {style}: weight {}", face.weight);
            // DejaVu Sans may have no oblique face installed; then the upright face is returned and
            // the renderer slants it (PowerPoint also slants Tahoma, which has no italic). An upright
            // request must never get an oblique face.
            if face.italic {
                assert!(style.contains("Italic"), "{family} {style}: got an oblique face");
            }
        }
    }
}

/// Width in points of `text` at `size` drawn with the document face (advances times x_scale).
fn width_pt(db: &FontDb, style: &str, size: f64, text: &str) -> f64 {
    let f = db.document_face("Tahoma", style);
    text.chars().map(|c| f.advance(f.glyph_for(c))).sum::<f64>() * f.x_scale() * size / f.units_per_em()
}

#[test]
fn condensed_widths_match_powerpoint_tahoma() {
    let db = FontDb::global();
    if !applies(db) {
        return;
    }
    // PowerPoint's 32 pt Tahoma Regular line widths (pt), as in tahoma_stand_in.rs.
    for (text, ppt) in [("29% of slides created in a typical", 469.64), ("percentage", 157.82), ("recent years, more people are using", 510.49)] {
        let w = width_pt(db, "Regular", 32.0, text);
        assert!((w / ppt - 1.0).abs() <= 0.02, "{text:?} at 32 pt Tahoma: {w:.2} pt, PowerPoint {ppt} pt");
    }
}

#[test]
fn other_families_keep_their_faces() {
    // Guards: Verdana stays uncondensed DejaVu Sans, Arial Narrow keeps 0.82, Arial is full width,
    // and asking for Tahoma first leaves no condensed face in the shared cache.
    let db = FontDb::global();
    let _ = db.document_face("Tahoma", "Regular");
    let _ = db.document_face("Tahoma", "Bold");
    assert_eq!(db.document_face("DejaVu Sans", "Regular").x_scale(), 1.0);
    assert_eq!(db.document_face("Arial", "Bold").x_scale(), 1.0);
    if !db.has_family("Verdana") && db.has_family("DejaVu Sans") {
        assert_eq!(db.document_face("Verdana", "Regular").x_scale(), 1.0);
    }
    if !db.has_family("Arial Narrow") {
        for style in ["Regular", "Bold"] {
            assert!((db.document_face("Arial Narrow", style).x_scale() - 0.82).abs() < 1e-9, "Arial Narrow {style}");
        }
    }
}
