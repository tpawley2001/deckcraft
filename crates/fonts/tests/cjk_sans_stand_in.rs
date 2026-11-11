//! Chinese, Japanese and Korean sans families (Microsoft JhengHei, Microsoft YaHei, SimHei, Meiryo,
//! MS Gothic, Yu Gothic) that aren't installed draw their Han text in a bundled CJK sans face, as
//! PowerPoint draws them, not in a Japanese Mincho (serif) face. Kai families draw in the bundled
//! Kai face; Song, Ming and Mincho families stay serif.

use deckcraft_fonts::FontDb;
use std::sync::Arc;

const SANS: [&str; 6] = ["Microsoft JhengHei", "Microsoft YaHei", "SimHei", "Meiryo", "MS Gothic", "Yu Gothic"];
const SANS_FACES: [&str; 3] = ["Noto Sans CJK SC", "BIZ UDPGothic", "Source Han Sans SC"];
const KAI: [&str; 2] = ["KaiTi", "DFKai-SB"];
const KAI_FACE: &str = "LXGW WenKai Lite";
const SERIF: [&str; 3] = ["SimSun", "MS Mincho", "PMingLiU"];
const HAN: [char; 1] = ['\u{4E2D}']; // 中

/// The face that draws `HAN` in a run asking for `family`.
fn han_face(db: &FontDb, family: &str) -> Arc<deckcraft_fonts::FontFace> {
    let chain = vec![db.document_face(family, "Regular")];
    db.cascade(&HAN, &chain, "Regular")
}

fn is_one_of(face: &str, names: &[&str]) -> bool {
    names.iter().any(|n| n.eq_ignore_ascii_case(face))
}

#[test]
fn cjk_sans_families_draw_han_text_in_a_sans_face() {
    let db = FontDb::global();
    if !SANS_FACES.iter().any(|f| db.has_family(f)) {
        return; // built without the CJK craft-fonts
    }
    for family in SANS {
        if db.has_family(family) {
            continue; // installed: drawn in itself
        }
        let face = han_face(db, family);
        assert!(is_one_of(&face.family, &SANS_FACES), "{family} Han text drawn in {}, want a CJK sans face", face.family);
    }
}

#[test]
fn kai_families_draw_han_text_in_the_kai_face() {
    let db = FontDb::global();
    if !db.has_family(KAI_FACE) {
        return;
    }
    for family in KAI {
        if db.has_family(family) {
            continue;
        }
        let face = han_face(db, family);
        assert!(face.family.eq_ignore_ascii_case(KAI_FACE), "{family} Han text drawn in {}, want {KAI_FACE}", face.family);
    }
}

#[test]
fn song_ming_and_mincho_families_stay_serif() {
    let db = FontDb::global();
    for family in SERIF {
        if db.has_family(family) {
            continue;
        }
        let face = han_face(db, family);
        assert!(!is_one_of(&face.family, &SANS_FACES), "{family} (serif) Han text drawn in sans {}", face.family);
    }
}
