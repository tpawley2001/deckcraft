//! A missing serif family drawn by a stand-in with the requested family's line split is drawn by a
//! copy of the stand-in's face (`FontDb::condensed`, its own id). The copy must draw exactly as
//! the stand-in's own face drawn by its own name: the same instance, weight, slant, scale,
//! advances and outlines. Only `line_split` may differ. Book Antiqua is drawn by Domitian when
//! that is installed, else by the closest-width serif (Merriweather): either way the glyphs are the
//! stand-in's own.

use super::*;

/// Missing serif families with measured widths, among them ones with a stand-in line split.
const FAMILIES: &[&str] = &["Book Antiqua", "Palatino Linotype", "Garamond", "Georgia", "Bookman Old Style", "Rockwell", "Century Schoolbook"];

const TEXT: &str = "Hamburgefonstiv";

#[test]
fn a_stand_in_copy_draws_as_the_stand_ins_own_face() {
    let db = FontDb::global();
    for family in FAMILIES {
        for style in ["Regular", "Bold", "Italic", "Bold Italic"] {
            let doc = db.document_face(family, style);
            if doc.family.eq_ignore_ascii_case(family) {
                continue; // installed: drawn in itself
            }
            let own = db.face(&doc.family, &doc.style);
            assert!(own.family.eq_ignore_ascii_case(&doc.family), "{family} {style}: {} not found by its own name", doc.family);
            let what = format!("{family} {style} drawn as {} {}", doc.family, doc.style);
            assert_eq!(doc.coords, own.coords, "{what}: instance");
            assert_eq!(doc.weight, own.weight, "{what}: weight");
            assert_eq!(doc.italic, own.italic, "{what}: slant");
            // A stand-in may be narrowed to the family's measured widths (`stand_in_outline_scale`);
            // apart from that scale it draws exactly as its own face.
            let narrowed = crate::fontdb::stand_in_outline_scale(family, &doc.family, style);
            assert_eq!(doc.x_scale(), own.x_scale() * narrowed, "{what}: horizontal scale");
            for c in TEXT.chars() {
                let g = doc.glyph_for(c);
                assert_eq!(g, own.glyph_for(c), "{what}: glyph for {c:?}");
                assert_eq!(doc.advance(g), own.advance(g), "{what}: design advance of {c:?}");
                if narrowed == 1.0 {
                    assert_eq!(doc.advance(g) * doc.x_scale(), own.advance(g) * own.x_scale(), "{what}: advance of {c:?}");
                    assert_eq!(db.outline(&doc, g).elements(), db.outline(&own, g).elements(), "{what}: outline of {c:?}");
                }
            }
        }
    }
}
