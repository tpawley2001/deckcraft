//! Batang (the Windows Korean serif face; PowerPoint draws Latin text in its own Latin glyphs) advances
//! by the widths PowerPoint's PDF export embeds for it, and draws in a serif stand-in when missing.
//! Expected widths are read from PowerPoint PDF `/Widths` arrays (4 decks agree on every value).

use deckcraft_fonts::{FontDb, has_measured_widths, measured_advance};

#[test]
fn batang_has_measured_widths() {
    assert!(has_measured_widths("Batang"));
    assert!(has_measured_widths("batang"), "case-insensitive like the other families");
    assert!(!has_measured_widths("BatangChe"), "BatangChe is not measured");
}

#[test]
fn batang_advances_match_powerpoint() {
    let cases: [(char, u16); 16] = [
        (' ', 333),
        ('$', 561),
        (',', 292),
        ('0', 596),
        ('9', 596),
        ('A', 736),
        ('I', 326),
        ('M', 895),
        ('W', 945),
        ('a', 542),
        ('f', 365),
        ('i', 289),
        ('m', 846),
        ('r', 439),
        ('w', 809),
        ('z', 500),
    ];
    for (ch, want) in cases {
        assert_eq!(measured_advance("Batang", false, ch), Some(want), "regular {ch:?}");
        assert_eq!(measured_advance("Batang", true, ch), Some(want), "bold shares regular {ch:?}");
    }
    // Not measured: falls back to the substitute's scaled advance, not a table entry.
    assert_eq!(measured_advance("Batang", false, 'Q'), None);
}

#[test]
fn missing_batang_draws_in_a_serif_stand_in() {
    let db = FontDb::global();
    if db.has_family("Batang") {
        return; // installed: drawn in itself
    }
    let serif: Vec<String> = ["Merriweather", "Liberation Serif"].iter().map(|n| db.face(n, "Regular").family.clone()).collect();
    for style in ["Regular", "Bold"] {
        let got = db.document_face("Batang", style).family.clone();
        assert!(serif.iter().any(|s| s.eq_ignore_ascii_case(&got)), "Batang {style}: drawn in {got}, expected one of {serif:?}");
    }
}
