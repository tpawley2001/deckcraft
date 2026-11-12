//! PowerPoint for Windows draws "CG Times" (a Times clone common in older office decks) in Times
//! New Roman: its PDF export embeds TimesNewRomanPSMT for such text. When CG Times is missing we
//! draw it the same way, not in the generic default face. "Helvetica-Narrow" is not drawn condensed:
//! PowerPoint draws it in plain Arial (24pt "MODEL" is 86.75pt wide, Arial's advances 86.61pt).

use deckcraft_fonts::{FontDb, MISSING_FONT_FAMILY};

const STYLES: [&str; 4] = ["Regular", "Bold", "Italic", "Bold Italic"];

fn family(name: &str, style: &str) -> String {
    FontDb::global().document_face(name, style).family.clone()
}

#[test]
fn cg_times_draws_like_times_new_roman() {
    if FontDb::global().has_family("CG Times") {
        return; // drawn as itself on this system
    }
    for style in STYLES {
        for name in ["CG Times", "cg times", "CG TIMES"] {
            let got = family(name, style);
            assert_eq!(got, family("Times New Roman", style), "{name} {style}");
            assert!(!got.eq_ignore_ascii_case(MISSING_FONT_FAMILY), "{name} {style}: {got} is the default face");
        }
    }
}

#[test]
fn helvetica_narrow_draws_like_arial() {
    if FontDb::global().has_family("Helvetica-Narrow") {
        return;
    }
    for style in STYLES {
        for name in ["Helvetica-Narrow", "helvetica-narrow"] {
            let got = family(name, style);
            assert_eq!(got, family("Arial", style), "{name} {style}");
            assert!(!got.eq_ignore_ascii_case(MISSING_FONT_FAMILY), "{name} {style}: {got} is the default face");
        }
    }
}

#[test]
fn other_cg_names_are_not_mapped() {
    for style in STYLES {
        let unknown = family("No Such Family Xyz", style);
        for name in ["CG Times (W1)", "CG Omega", "Helvetica-Condensed"] {
            if FontDb::global().has_family(name) {
                continue;
            }
            assert_eq!(family(name, style), unknown, "{name} {style}");
        }
    }
}
