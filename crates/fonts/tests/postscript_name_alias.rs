//! A run font named by its PostScript name ("ArialMT", "TimesNewRomanPSMT", ...) is drawn by
//! PowerPoint in the family itself (its PDF export embeds Arial for "ArialMT" text, with the same
//! line wraps). When the name is not installed we draw it as the family too, not in the generic
//! default face. Only these exact names are mapped: there is no suffix-stripping rule.

use deckcraft_fonts::{FontDb, MISSING_FONT_FAMILY};

const STYLES: [&str; 4] = ["Regular", "Bold", "Italic", "Bold Italic"];
const ARIAL: &[&str] = &["ArialMT", "arialmt", "Arial-BoldMT", "Arial-ItalicMT", "Arial-BoldItalicMT"];
const TIMES: &[&str] = &["TimesNewRomanPSMT", "TimesNewRomanPS-BoldMT", "TimesNewRomanPS-ItalicMT", "TimesNewRomanPS-BoldItalicMT"];

fn family(name: &str, style: &str) -> String {
    FontDb::global().document_face(name, style).family.clone()
}

fn draws_like(names: &[&str], base: &str) {
    for name in names {
        if FontDb::global().has_family(name) {
            continue; // drawn as itself on this system
        }
        for style in STYLES {
            let got = family(name, style);
            assert_eq!(got, family(base, style), "{name} {style}");
            assert!(!got.eq_ignore_ascii_case(MISSING_FONT_FAMILY), "{name} {style}: {got} is the default face");
        }
    }
}

#[test]
fn arial_postscript_names_draw_like_arial() {
    draws_like(ARIAL, "Arial");
}

#[test]
fn times_postscript_names_draw_like_times_new_roman() {
    draws_like(TIMES, "Times New Roman");
}

#[test]
fn other_postscript_like_names_are_not_mapped() {
    // PowerPoint drew "Verdana-Bold" text in neither Verdana nor Arial: no generic rule.
    for style in STYLES {
        let unknown = family("No Such Family Xyz", style);
        for name in ["Verdana-Bold", "Times-Bold", "ArialMTX", "Arial-Black-MT"] {
            if FontDb::global().has_family(name) {
                continue;
            }
            assert_eq!(family(name, style), unknown, "{name} {style}");
        }
    }
}
