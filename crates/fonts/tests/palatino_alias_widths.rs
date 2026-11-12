//! PowerPoint for Windows draws text in a font family named plain "Palatino" with Palatino
//! Linotype (its PDF export embeds PalatinoLinotype-Roman and the lines break the same). When
//! neither is installed, "Palatino" takes Palatino Linotype's measured widths and serif stand-in
//! instead of the sans face used for unknown families.

use deckcraft_fonts::{FontDb, MISSING_FONT_FAMILY, has_measured_widths, measured_advance_styled};

const STYLES: [(&str, bool, bool); 4] = [("Regular", false, false), ("Bold", true, false), ("Italic", false, true), ("Bold Italic", true, true)];

#[test]
fn palatino_has_measured_widths_in_any_case() {
    for name in ["Palatino", "palatino ", "PALATINO", " Palatino"] {
        assert!(has_measured_widths(name), "{name:?}");
    }
}

#[test]
fn palatino_widths_are_palatino_linotype_widths() {
    for (style, bold, italic) in STYLES {
        assert!(measured_advance_styled("Palatino", bold, italic, 'a').is_some(), "{style} 'a' has a measured width");
        for c in ('a'..='z').chain('A'..='Z').chain('0'..='9') {
            let want = measured_advance_styled("Palatino Linotype", bold, italic, c);
            assert_eq!(measured_advance_styled("Palatino", bold, italic, c), want, "{style} {c:?}");
        }
    }
}

#[test]
fn other_palatino_names_are_not_aliased() {
    for name in ["Palatino Sans", "Palatino Nova", "Palatin", "Palatino Linotype Sans"] {
        assert!(!has_measured_widths(name), "{name:?}");
    }
}

#[test]
fn missing_palatino_draws_like_missing_palatino_linotype() {
    let db = FontDb::global();
    if db.has_family("Palatino") || db.has_family("Palatino Linotype") {
        return; // drawn as itself on this system
    }
    for (style, _, _) in STYLES {
        let got = db.document_face("Palatino", style).family.clone();
        let want = db.document_face("Palatino Linotype", style).family.clone();
        assert_eq!(got, want, "{style}");
        assert!(!got.eq_ignore_ascii_case(MISSING_FONT_FAMILY), "{style}: {got} is the sans default");
    }
}
