//! Serif families with PowerPoint-measured widths but no bundled twin (Century Schoolbook, Bookman
//! Old Style...) draw in an open serif stand-in, the one whose widths are closest to the measured
//! ones, not in a sans face. Families with their own stand-in rules keep them.

use deckcraft_fonts::{FALLBACK_FAMILY, FontDb, MISSING_FONT_FAMILY, MeasuredWidths, substitutes};

const SERIF_MEASURED: [&str; 10] = [
    "Batang",
    "Century Schoolbook",
    "Century",
    "Bookman Old Style",
    "Lucida Fax",
    "Rockwell",
    "Elephant",
    "Footlight MT Light",
    "Felix Titling",
    "Calisto MT",
];
const SERIF_STAND_INS: [&str; 2] = ["Merriweather", "Liberation Serif"];

fn ln_ratio(family: &str, style: &str, face: &deckcraft_fonts::FontFace) -> Option<f64> {
    let m = MeasuredWidths::for_face_styled(family, style.contains("Bold"), style.contains("Italic"), face)?;
    let r = m.advance('\u{E000}', 1.0);
    (r.is_finite() && r > 0.0).then(|| r.ln().abs())
}

/// The closest-width face among `names` (first wins a tie), as `closest_width_stand_in` picks.
fn closest(family: &str, style: &str, names: &[&str]) -> Option<String> {
    let db = FontDb::global();
    let mut best: Option<(f64, String)> = None;
    let mut seen = Vec::<String>::new();
    for n in names {
        let face = db.face(n, style);
        if seen.iter().any(|s| s.eq_ignore_ascii_case(&face.family)) {
            continue;
        }
        seen.push(face.family.clone());
        let Some(d) = ln_ratio(family, style, &face) else { continue };
        if best.as_ref().is_none_or(|(bd, _)| d < *bd) {
            best = Some((d, face.family.clone()));
        }
    }
    best.map(|b| b.1)
}

#[test]
fn serif_measured_families_list_serif_substitutes() {
    for family in SERIF_MEASURED {
        let subs = substitutes(family);
        assert_eq!(subs, &SERIF_STAND_INS[..], "{family}");
        assert_eq!(substitutes(&family.to_ascii_lowercase()), subs, "{family} lower-case");
    }
}

#[test]
fn serif_measured_families_draw_in_the_closest_serif_stand_in() {
    let db = FontDb::global();
    let serif_faces: Vec<String> = SERIF_STAND_INS.iter().map(|n| db.face(n, "Regular").family.clone()).collect();
    for family in SERIF_MEASURED {
        if db.has_family(family) {
            continue; // installed: drawn in itself
        }
        for style in ["Regular", "Bold", "Italic"] {
            let got = db.document_face(family, style).family.clone();
            assert!(serif_faces.iter().any(|s| s.eq_ignore_ascii_case(&got)), "{family} {style}: drawn in {got}, expected one of {serif_faces:?}");
            if let Some(want) = closest(family, style, &SERIF_STAND_INS) {
                assert_eq!(got, want, "{family} {style}: the closer serif by width");
            }
        }
    }
}

#[test]
fn other_measured_families_keep_their_stand_ins() {
    // Unchanged rule for families outside the serif list: substitutes, then Calibri's stand-in,
    // Liberation Sans and the default family all compete.
    let db = FontDb::global();
    for family in ["Verdana", "Comic Sans MS"] {
        if db.has_family(family) {
            continue;
        }
        let mut names: Vec<&str> = substitutes(family).to_vec();
        names.extend([MISSING_FONT_FAMILY, "Liberation Sans", FALLBACK_FAMILY]);
        for style in ["Regular", "Bold"] {
            let want = closest(family, style, &names).unwrap_or_else(|| db.face(MISSING_FONT_FAMILY, style).family.clone());
            assert_eq!(db.document_face(family, style).family.clone(), want, "{family} {style}");
        }
    }
}
