//! More missing Windows families drawn with a stand-in keep the requested family's baseline split
//! (`FontFace::line_split`), as PowerPoint places the baseline. Expected splits are the requested
//! family's ascent / (ascent + descent) in 1/1000 em, measured from PowerPoint's PDF export.

use super::*;

/// (requested family, ascent, descent) in 1/1000 em.
const MEASURED: &[(&str, f64, f64)] = &[
    ("Century Gothic", 1006.0, 208.0),
    ("Trebuchet MS", 939.0, 205.0),
    ("Gill Sans MT", 929.0, 230.0),
    ("Franklin Gothic Book", 917.0, 190.0),
    ("Franklin Gothic Medium", 917.0, 190.0),
    ("Georgia", 917.0, 217.0),
    ("Bookman Old Style", 942.0, 225.0),
    ("Rockwell", 946.0, 223.0),
    ("Century Schoolbook", 986.0, 195.0),
    ("Century", 986.0, 195.0),
];

fn own_split(f: &FontFace) -> f64 {
    use skrifa::raw::TableProvider;
    let font = skrifa::FontRef::new(f.data()).unwrap();
    let os2 = font.os2().unwrap();
    let upem = font.head().unwrap().units_per_em() as f64;
    let (a, d) = (os2.us_win_ascent() as f64, os2.us_win_descent() as f64);
    // The crate's own rule: a Windows extent over 1.5 em is placed at 0.81.
    if a + d > upem * 1.5 { 0.81 } else { a / (a + d) }
}

#[test]
fn more_stand_ins_take_the_requested_familys_line_split() {
    let db = FontDb::global();
    for (family, a, d) in MEASURED {
        for style in ["Regular", "Bold"] {
            let face = db.document_face(family, style);
            if face.family.eq_ignore_ascii_case(family) {
                continue; // the real family is installed: its own metrics apply
            }
            let want = a / (a + d);
            assert!((face.line_split - want).abs() < 1e-4, "{family} {style} drawn as {}: line_split {} want {want}", face.family, face.line_split);
        }
    }
}

#[test]
fn century_gothic_baseline_moves_down_against_its_stand_in() {
    let db = FontDb::global();
    let face = db.document_face("Century Gothic", "Regular");
    if face.family.eq_ignore_ascii_case("Century Gothic") {
        return;
    }
    assert!(face.line_split > 0.82, "{} {}", face.family, face.line_split);
}

#[test]
fn stand_in_families_by_their_own_name_keep_their_own_split() {
    let db = FontDb::global();
    for (family, _, _) in MEASURED {
        let _ = db.document_face(family, "Regular");
    }
    for family in ["Poppins", "Montserrat", "Open Sans", "Carlito", "Merriweather", "Liberation Sans"] {
        let face = db.document_face(family, "Regular");
        if !face.family.eq_ignore_ascii_case(family) {
            continue; // not bundled in this build
        }
        let own = own_split(&face);
        if !(own > 0.0 && own < 1.0) {
            continue;
        }
        assert!((face.line_split - own).abs() < 1e-9, "{family}: {} vs own {own}", face.line_split);
    }
}
