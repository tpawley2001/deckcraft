//! Georgia, Garamond, Book Antiqua and Palatino Linotype without the fonts draw in an open serif
//! stand-in (Merriweather or Liberation Serif, the closer by measured width), never a sans face.
//! A design look-alike, when installed (EB Garamond for Garamond, Domitian for Book Antiqua and
//! Palatino Linotype), wins over both.

use deckcraft_fonts::{FontDb, MeasuredWidths, design_look_alike, is_serif_measured_family};

const SERIF: [&str; 4] = ["Georgia", "Garamond", "Book Antiqua", "Palatino Linotype"];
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
fn serif_families_with_substitutes_use_the_serif_rule() {
    for family in SERIF {
        assert!(is_serif_measured_family(family), "{family}");
        assert!(is_serif_measured_family(&format!(" {} ", family.to_ascii_uppercase())), "{family} trimmed, upper-case");
    }
    assert!(is_serif_measured_family("Palatino"));
    assert!(!is_serif_measured_family("Verdana"));
}

#[test]
fn serif_families_with_substitutes_draw_in_the_closest_serif_stand_in() {
    let db = FontDb::global();
    let serif_faces: Vec<String> = SERIF_STAND_INS.iter().map(|n| db.face(n, "Regular").family.clone()).collect();
    for family in SERIF {
        if db.has_family(family) {
            continue; // installed: drawn in itself
        }
        for style in ["Regular", "Bold", "Italic"] {
            let got = db.document_face(family, style).family.clone();
            if let Some(look_alike) = design_look_alike(family).filter(|n| db.has_family(n)) {
                assert!(got.eq_ignore_ascii_case(look_alike), "{family} {style}: drawn in {got}, expected the look-alike {look_alike}");
                continue;
            }
            assert!(serif_faces.iter().any(|s| s.eq_ignore_ascii_case(&got)), "{family} {style}: drawn in {got}, expected one of {serif_faces:?}");
            if let Some(want) = closest(family, style, &SERIF_STAND_INS) {
                assert_eq!(got, want, "{family} {style}: the closer serif by width");
            }
        }
    }
}
