//! PowerPoint for Windows draws text in "Lucida Grande" (the macOS UI font, common in decks made on
//! a Mac) with Segoe UI: its PDF export embeds SegoeUI/SegoeUI-Bold for such text, and the word
//! "Compression" in 42pt bold measures 255.59pt wide, Segoe UI Bold's measured advances. When
//! Lucida Grande is missing it takes Segoe UI's measured widths and stand-in, not the sans default.

use deckcraft_fonts::{FontDb, MISSING_FONT_FAMILY, has_measured_widths, measured_advance_styled};

const STYLES: [(&str, bool, bool); 4] = [("Regular", false, false), ("Bold", true, false), ("Italic", false, true), ("Bold Italic", true, true)];

#[test]
fn lucida_grande_has_measured_widths_in_any_case() {
    for name in ["Lucida Grande", " lucida grande", "LUCIDA GRANDE"] {
        assert!(has_measured_widths(name), "{name:?}");
    }
}

#[test]
fn lucida_grande_widths_are_segoe_ui_widths() {
    for (style, bold, italic) in STYLES {
        assert!(measured_advance_styled("Lucida Grande", bold, italic, 'e').is_some(), "{style} 'e' has a measured width");
        for c in ('a'..='z').chain('A'..='Z').chain('0'..='9') {
            let want = measured_advance_styled("Segoe UI", bold, italic, c);
            assert_eq!(measured_advance_styled("Lucida Grande", bold, italic, c), want, "{style} {c:?}");
        }
    }
}

#[test]
fn bold_title_word_matches_powerpoints_pdf_width() {
    // PowerPoint's PDF: "Compression", 42pt bold Lucida Grande, 241.25pt .. 496.84pt = 255.59pt.
    let em: u32 = "Compression".chars().map(|c| u32::from(measured_advance_styled("Lucida Grande", true, false, c).expect("measured"))).sum();
    let pt = f64::from(em) * 42.0 / 1000.0;
    assert!((pt - 255.59).abs() < 0.5, "{pt}pt");
}

#[test]
fn other_lucida_names_are_not_aliased() {
    for name in ["LucidaGrande", "Lucida Grande UI", "Lucida"] {
        assert!(!has_measured_widths(name), "{name:?}");
    }
    // Lucida Sans Unicode keeps its own table.
    assert_eq!(measured_advance_styled("Lucida Sans Unicode", false, false, 'a'), Some(552));
    assert_eq!(measured_advance_styled("Lucida Sans Unicode", false, false, 'W'), Some(855));
}

#[test]
fn missing_lucida_grande_draws_like_missing_segoe_ui() {
    let db = FontDb::global();
    if db.has_family("Lucida Grande") || db.has_family("Segoe UI") {
        return; // drawn as itself on this system
    }
    for (style, _, _) in STYLES {
        let got = db.document_face("Lucida Grande", style).family.clone();
        let want = db.document_face("Segoe UI", style).family.clone();
        assert_eq!(got, want, "{style}");
        assert!(!got.eq_ignore_ascii_case(MISSING_FONT_FAMILY), "{style}: {got} is the sans default");
    }
}
