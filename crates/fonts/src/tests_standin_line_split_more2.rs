//! Two more missing Windows families drawn by a stand-in keep the requested family's baseline split
//! (`FontFace::line_split`). Expected splits are ascent / (ascent + descent) in 1/1000 em, measured from
//! the font descriptors in PowerPoint's PDF export.

use super::*;

/// (requested family, ascent, descent) in 1/1000 em.
const MEASURED: &[(&str, f64, f64)] = &[("Arial Rounded MT Bold", 946.0, 210.0), ("Monotype Corsiva", 790.0, 259.0)];

#[test]
fn further_stand_ins_take_the_requested_familys_line_split() {
    let db = FontDb::global();
    for (family, a, d) in MEASURED {
        for style in ["Regular", "Bold"] {
            let face = db.document_face(family, style);
            if face.family.eq_ignore_ascii_case(family) {
                continue; // the real family is installed: its own metrics apply
            }
            let want = a / (a + d);
            assert!((face.line_split - want).abs() < 0.003, "{family} {style} drawn as {}: line_split {} want {want}", face.family, face.line_split);
        }
    }
}
