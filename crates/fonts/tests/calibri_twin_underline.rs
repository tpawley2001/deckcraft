//! Calibri text is drawn with Carlito, but PowerPoint draws Calibri's single underline thinner and
//! lower than Carlito's `post` table says. Measured from PowerPoint's PDF export of a Calibri Bold
//! 16 pt underlined run: top edge 1.85 pt below the baseline, 1.0 pt thick.

use deckcraft_fonts::FontDb;

/// (top edge below the baseline, thickness) in points at `size`.
fn underline_pt(family: &str, style: &str, size: f64) -> (String, f64, f64) {
    let f = FontDb::global().face(family, style);
    let k = size / f.upem;
    (f.family.clone(), f.underline.0 * k, f.underline.1 * k)
}

#[test]
fn calibri_underline_matches_powerpoint() {
    for style in ["Regular", "Bold"] {
        let (family, top, thick) = underline_pt("Calibri", style, 16.0);
        assert_eq!(family, "Carlito", "Calibri {style} is drawn with Carlito");
        assert!((top - 1.85).abs() <= 0.12, "Calibri {style} 16 pt underline top {top:.2} pt, PowerPoint 1.85");
        assert!((thick - 1.0).abs() <= 0.1, "Calibri {style} 16 pt underline thickness {thick:.2} pt, PowerPoint 1.0");
    }
}

#[test]
fn caladea_keeps_its_own_underline() {
    let f = FontDb::global().face("Caladea", "Regular");
    assert_eq!(f.family, "Caladea");
    assert!((f.underline.0 / f.upem - 0.075).abs() < 1e-6 && (f.underline.1 / f.upem - 0.050).abs() < 1e-6, "{:?}", f.underline);
}
