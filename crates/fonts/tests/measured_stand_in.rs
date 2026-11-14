//! A missing family that has PowerPoint-measured widths is drawn in the available stand-in whose
//! widths are closest to the measured ones (smallest |ln ratio|), not in the narrow Calibri fallback.
//! Serif families (Georgia, Garamond...) choose among serif stand-ins only: `serif_substitutes_stay_serif.rs`.

use deckcraft_fonts::{FALLBACK_FAMILY, FontDb, MISSING_FONT_FAMILY, MeasuredWidths, substitutes};

/// Table width over substitute width: a character no table has takes `substitute * ratio`.
fn ratio(family: &str, bold: bool, italic: bool, face: &deckcraft_fonts::FontFace) -> Option<f64> {
    let m = MeasuredWidths::for_face_styled(family, bold, italic, face)?;
    let r = m.advance('\u{E000}', 1.0);
    (r.is_finite() && r > 0.0).then_some(r)
}

fn expected_family(family: &str, style: &str) -> String {
    let db = FontDb::global();
    let bold = style.contains("Bold");
    let italic = style.contains("Italic");
    let mut names: Vec<&str> = substitutes(family).to_vec();
    names.extend([MISSING_FONT_FAMILY, "Liberation Sans", FALLBACK_FAMILY]);
    let mut seen = Vec::<String>::new();
    let mut best: Option<(f64, String)> = None;
    for n in names {
        let face = db.face(n, style);
        if seen.iter().any(|s| s.eq_ignore_ascii_case(&face.family)) {
            continue;
        }
        seen.push(face.family.clone());
        let Some(r) = ratio(family, bold, italic, &face) else { continue };
        let d = r.ln().abs();
        if best.as_ref().is_none_or(|(bd, _)| d < *bd) {
            best = Some((d, face.family.clone()));
        }
    }
    best.map(|b| b.1).unwrap_or_else(|| db.face(MISSING_FONT_FAMILY, style).family.clone())
}

#[test]
fn measured_families_take_the_closest_width_stand_in() {
    let db = FontDb::global();
    // Arial Narrow is drawn as condensed Liberation Sans instead: `arial_narrow_condensed.rs`.
    for family in ["Verdana", "Comic Sans MS", "Arial Black"] {
        if db.has_family(family) {
            continue; // installed: drawn in itself
        }
        for style in ["Regular", "Bold", "Italic"] {
            assert_eq!(db.document_face(family, style).family, expected_family(family, style), "{family} {style}");
        }
    }
}

#[test]
fn verdana_is_not_drawn_in_calibri_when_a_closer_face_exists() {
    let db = FontDb::global();
    if db.has_family("Verdana") {
        return;
    }
    let calibri = db.face(MISSING_FONT_FAMILY, "Regular");
    let chosen = db.document_face("Verdana", "Regular");
    let rc = ratio("Verdana", false, false, &calibri).unwrap_or(1.0).ln().abs();
    let rs = ratio("Verdana", false, false, &chosen).unwrap_or(1.0).ln().abs();
    assert!(rs <= rc + 1e-12, "chosen {} |ln r| {rs} vs Calibri stand-in {} {rc}", chosen.family, calibri.family);
}

#[test]
fn tahoma_and_unmeasured_families_keep_their_fallbacks() {
    let db = FontDb::global();
    if !db.has_family("Tahoma") && !db.has_family("DejaVu Sans") {
        assert_eq!(db.document_face("Tahoma", "Regular").family, db.face("Liberation Sans", "Regular").family);
    }
    for missing in ["Qqq Nonexistent", "Avenir Next Qqq"] {
        assert_eq!(db.document_face(missing, "Regular").family, db.face(MISSING_FONT_FAMILY, "Regular").family, "{missing}");
    }
}
