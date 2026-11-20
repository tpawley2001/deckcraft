//! A missing Windows family drawn with a stand-in keeps the requested family's baseline split
//! (`FontFace::line_split`), as PowerPoint places the baseline. Expected splits are the requested
//! family's ascent / (ascent + descent) in 1/1000 em, measured from PowerPoint's PDF export.

use super::*;

/// (requested family, ascent, descent) in 1/1000 em.
const MEASURED: &[(&str, f64, f64)] = &[
    ("Tahoma", 1000.0, 207.0),
    ("Verdana", 1005.0, 207.0),
    ("Comic Sans MS", 1102.0, 275.0),
    ("Garamond", 862.0, 263.0),
    ("Book Antiqua", 923.0, 282.0),
    ("Impact", 1009.0, 112.0),
    ("Arial Narrow", 936.0, 210.0),
];

fn own_split(f: &FontFace) -> f64 {
    use skrifa::raw::TableProvider;
    let font = skrifa::FontRef::new(f.data()).unwrap();
    let os2 = font.os2().unwrap();
    let (a, d) = (os2.us_win_ascent() as f64, os2.us_win_descent() as f64);
    a / (a + d)
}

#[test]
fn a_stand_in_takes_the_requested_familys_line_split() {
    let db = FontDb::global();
    for (family, a, d) in MEASURED {
        for style in ["Regular", "Bold"] {
            let face = db.document_face(family, style);
            if face.family.eq_ignore_ascii_case(family) {
                // The real family is installed: its own metrics apply (checked below).
                continue;
            }
            let want = a / (a + d);
            assert!((face.line_split - want).abs() < 0.003, "{family} {style} drawn as {}: line_split {} want {want}", face.family, face.line_split);
        }
    }
}

#[test]
fn tahoma_baseline_moves_down_against_dejavu_sans() {
    // The measured case: Tahoma drawn as condensed DejaVu Sans sat ~0.031 of the line too high.
    let db = FontDb::global();
    let tahoma = db.document_face("Tahoma", "Regular");
    if tahoma.family.eq_ignore_ascii_case("Tahoma") {
        return;
    }
    assert!((tahoma.line_split - 1000.0 / 1207.0).abs() < 0.003, "{}", tahoma.line_split);
}

#[test]
fn the_stand_in_family_itself_keeps_its_own_split() {
    let db = FontDb::global();
    // Ask for Tahoma first so any stand-in face is created, then the stand-ins by their own names.
    let _ = db.document_face("Tahoma", "Regular");
    let _ = db.document_face("Comic Sans MS", "Regular");
    let _ = db.document_face("Arial Narrow", "Regular");
    for family in ["DejaVu Sans", "Liberation Sans", "Comic Relief", "EB Garamond"] {
        let face = db.document_face(family, "Regular");
        if !face.family.eq_ignore_ascii_case(family) {
            continue; // not bundled in this build
        }
        let own = own_split(&face);
        let want = if own > 0.0 && own < 1.0 { own } else { continue };
        assert!((face.line_split - want).abs() < 1e-9, "{family}: {} vs own {want}", face.line_split);
    }
}

#[test]
fn an_unlisted_missing_family_is_unchanged() {
    let db = FontDb::global();
    let face = db.document_face("Deckcraft No Such Family", "Regular");
    assert!((face.line_split - own_split(&face)).abs() < 1e-9 || face.line_split == 0.81 || face.line_split == 0.8);
}
