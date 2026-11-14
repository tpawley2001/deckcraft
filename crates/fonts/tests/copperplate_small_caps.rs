//! Copperplate Gothic's lowercase letters are small capitals by design, and PowerPoint always has
//! the font. Without it DeckCraft draws them with the stand-in's capital outlines at 0.80 of the
//! capital height: PowerPoint's PDF export of a Copperplate Gothic Bold title has flat-topped
//! lowercase ink 52.5 pt high beside a 66.0 pt round capital 'S' (with overshoot).

use deckcraft_fonts::{DESIGN_SMALL_CAP_SCALE, FontDb, design_small_cap, small_caps_by_design};

fn installed(family: &str) -> bool {
    FontDb::global().has_family(family)
}

#[test]
fn copperplate_families_are_small_caps_by_design() {
    for f in ["Copperplate Gothic Bold", "Copperplate Gothic Light", "copperplate gothic bold", "COPPERPLATE GOTHIC LIGHT"] {
        assert!(small_caps_by_design(f), "{f}");
    }
    for f in ["Calibri", "Arial", "Felix Titling", "Copperplate", "Gothic"] {
        assert!(!small_caps_by_design(f), "{f}");
    }
}

#[test]
fn scale_is_powerpoints() {
    assert!((DESIGN_SMALL_CAP_SCALE - 0.80).abs() < 0.04 + 1e-9, "{DESIGN_SMALL_CAP_SCALE}");
}

#[test]
fn missing_copperplate_lowercase_draws_as_scaled_capitals() {
    let fam = "Copperplate Gothic Bold";
    if installed(fam) {
        return; // drawn as itself
    }
    for (c, up) in [('u', 'U'), ('p', 'P'), ('e', 'E'), ('q', 'Q'), ('z', 'Z')] {
        assert_eq!(design_small_cap(fam, c), Some((up, DESIGN_SMALL_CAP_SCALE)), "{c}");
    }
    for c in ['S', 'A', '1', '/', ':', ' ', 'ß'] {
        assert_eq!(design_small_cap(fam, c), None, "{c:?} draws as itself");
    }
}

#[test]
fn other_families_are_unchanged() {
    for fam in ["Calibri", "Arial", "Felix Titling"] {
        for c in ['u', 'p', 'S'] {
            assert_eq!(design_small_cap(fam, c), None, "{fam} {c}");
        }
    }
}
