//! PowerPoint for Windows draws the classic Mac system fonts with Office fonts: "Geneva" in Arial
//! and "New York" in Times New Roman (its PDF export embeds ArialMT / TimesNewRomanPSMT for such
//! text). When they are missing we draw them the same way, not in the generic default face.

use deckcraft_fonts::{FontDb, MISSING_FONT_FAMILY};

const STYLES: [&str; 4] = ["Regular", "Bold", "Italic", "Bold Italic"];

fn family(name: &str, style: &str) -> String {
    FontDb::global().document_face(name, style).family.clone()
}

#[test]
fn geneva_draws_like_arial() {
    if FontDb::global().has_family("Geneva") {
        return; // drawn as itself on this system
    }
    for style in STYLES {
        for name in ["Geneva", "GENEVA", "geneva"] {
            let got = family(name, style);
            assert_eq!(got, family("Arial", style), "{name} {style}");
            assert!(!got.eq_ignore_ascii_case(MISSING_FONT_FAMILY), "{name} {style}: {got} is the default face");
        }
    }
}

#[test]
fn new_york_draws_like_times_new_roman() {
    if FontDb::global().has_family("New York") {
        return;
    }
    for style in STYLES {
        let got = family("New York", style);
        assert_eq!(got, family("Times New Roman", style), "{style}");
        assert!(!got.eq_ignore_ascii_case(MISSING_FONT_FAMILY), "{style}: {got} is the default face");
    }
}

#[test]
fn similar_names_are_not_mapped() {
    for style in STYLES {
        let unknown = family("No Such Family Xyz", style);
        for name in ["New Yorker", "Genevieve"] {
            if FontDb::global().has_family(name) {
                continue;
            }
            assert_eq!(family(name, style), unknown, "{name} {style}");
        }
    }
}
