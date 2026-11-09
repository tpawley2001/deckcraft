//! Measured advance widths (1/1000 em) for serif and modern families PowerPoint has but DeckCraft
//! cannot bundle, with per-style italic tables. Expected values were measured from the font
//! `Widths` arrays of PDFs PowerPoint exported.

use deckcraft_fonts::{FontDb, MeasuredWidths, has_measured_widths, measured_advance, measured_advance_styled};

#[test]
fn every_family_has_a_table() {
    for f in
        ["Garamond", "Georgia", "Book Antiqua", "Century Gothic", "Trebuchet MS", "Aptos", "Aptos Display", "Arial Rounded MT Bold", " book antiqua "]
    {
        assert!(has_measured_widths(f), "{f}");
    }
}

/// (family, bold, italic, char, PowerPoint's advance). Styles without their own table fall back:
/// bold italic -> bold, italic -> regular; one-table families use it for every style.
#[test]
fn styled_advances() {
    let cases: &[(&str, bool, bool, char, u16)] = &[
        ("Garamond", false, false, ' ', 250),
        ("Garamond", false, false, 'L', 573),
        ("Garamond", false, false, 'é', 417),
        ("Garamond", true, false, ' ', 250),
        ("Garamond", true, false, 'P', 615),
        ("Garamond", true, false, 'z', 469),
        ("Garamond", false, true, ' ', 250),
        ("Garamond", false, true, 'T', 583),
        ("Garamond", false, true, 'y', 333),
        ("Garamond", true, true, ' ', 250),
        ("Garamond", true, true, 'P', 615),
        ("Garamond", true, true, 'z', 469),
        ("Georgia", false, false, ' ', 241),
        ("Georgia", false, false, 'P', 610),
        ("Georgia", false, false, '»', 581),
        ("Georgia", true, false, ' ', 254),
        ("Georgia", true, false, 'O', 820),
        ("Georgia", true, false, '~', 703),
        ("Georgia", false, true, ' ', 241),
        ("Georgia", false, true, 'g', 573),
        ("Georgia", false, true, 'u', 575),
        ("Georgia", true, true, ' ', 254),
        ("Georgia", true, true, 'a', 660),
        ("Georgia", true, true, 'y', 669),
        ("Book Antiqua", false, false, ' ', 250),
        ("Book Antiqua", false, false, 'N', 831),
        ("Book Antiqua", false, false, '~', 606),
        ("Book Antiqua", true, false, ' ', 250),
        ("Book Antiqua", true, false, 'O', 833),
        ("Book Antiqua", true, false, '±', 549),
        ("Book Antiqua", false, true, ' ', 250),
        ("Book Antiqua", false, true, 'S', 556),
        ("Book Antiqua", false, true, 'y', 500),
        ("Book Antiqua", true, true, ' ', 250),
        ("Book Antiqua", true, true, 'a', 556),
        ("Book Antiqua", true, true, 'y', 556),
        ("Century Gothic", false, false, ' ', 277),
        ("Century Gothic", false, false, 'O', 869),
        ("Century Gothic", false, false, '~', 606),
        ("Century Gothic", true, false, ' ', 280),
        ("Century Gothic", true, false, 'P', 560),
        ("Century Gothic", true, false, 'z', 460),
        ("Century Gothic", false, true, ' ', 277),
        ("Century Gothic", false, true, 'U', 655),
        ("Century Gothic", false, true, 'y', 536),
        ("Century Gothic", true, true, ' ', 280),
        ("Century Gothic", true, true, 'b', 660),
        ("Century Gothic", true, true, 'y', 580),
        ("Trebuchet MS", false, false, ' ', 301),
        ("Trebuchet MS", false, false, 'L', 506),
        ("Trebuchet MS", false, false, 'z', 475),
        ("Trebuchet MS", true, false, ' ', 301),
        ("Trebuchet MS", true, false, 'P', 587),
        ("Trebuchet MS", true, false, 'z', 528),
        ("Trebuchet MS", false, true, ' ', 301),
        ("Trebuchet MS", false, true, 'f', 401),
        ("Trebuchet MS", false, true, 'y', 493),
        ("Trebuchet MS", true, true, ' ', 301),
        ("Trebuchet MS", true, true, 'P', 587),
        ("Trebuchet MS", true, true, 'z', 528),
        ("Aptos", false, false, ' ', 203),
        ("Aptos", false, false, 'R', 606),
        ("Aptos", false, false, 'z', 438),
        ("Aptos", true, false, ' ', 203),
        ("Aptos", true, false, '9', 534),
        ("Aptos", true, false, 'x', 495),
        ("Aptos", false, true, 'a', 532),
        ("Aptos", false, true, 'i', 231),
        ("Aptos", false, true, 't', 313),
        ("Aptos", true, true, ' ', 203),
        ("Aptos", true, true, '9', 534),
        ("Aptos", true, true, 'x', 495),
        ("Aptos Display", false, false, ' ', 193),
        ("Aptos Display", false, false, 'g', 439),
        ("Aptos Display", false, false, 'w', 716),
        ("Aptos Display", true, false, ' ', 193),
        ("Aptos Display", true, false, 'g', 439),
        ("Aptos Display", true, false, 'w', 716),
        ("Aptos Display", false, true, ' ', 193),
        ("Aptos Display", false, true, 'g', 439),
        ("Aptos Display", false, true, 'w', 716),
        ("Aptos Display", true, true, ' ', 193),
        ("Aptos Display", true, true, 'g', 439),
        ("Aptos Display", true, true, 'w', 716),
        ("Arial Rounded MT Bold", false, false, ' ', 250),
        ("Arial Rounded MT Bold", false, false, 'O', 792),
        ("Arial Rounded MT Bold", false, false, '½', 854),
        ("Arial Rounded MT Bold", true, false, ' ', 250),
        ("Arial Rounded MT Bold", true, false, 'O', 792),
        ("Arial Rounded MT Bold", true, false, '½', 854),
        ("Arial Rounded MT Bold", false, true, ' ', 250),
        ("Arial Rounded MT Bold", false, true, 'O', 792),
        ("Arial Rounded MT Bold", false, true, '½', 854),
        ("Arial Rounded MT Bold", true, true, ' ', 250),
        ("Arial Rounded MT Bold", true, true, 'O', 792),
        ("Arial Rounded MT Bold", true, true, '½', 854),
    ];
    for &(f, bold, italic, ch, w) in cases {
        assert_eq!(measured_advance_styled(f, bold, italic, ch), Some(w), "{f} bold={bold} italic={italic} {ch:?}");
    }
}

#[test]
fn italic_differs_from_upright_where_powerpoint_differs() {
    assert_eq!(measured_advance_styled("Garamond", false, false, 'A'), Some(677));
    assert_eq!(measured_advance_styled("Garamond", false, true, 'A'), Some(760));
    assert_eq!(measured_advance_styled("Georgia", false, true, 'a'), Some(573));
    assert_eq!(measured_advance_styled("Book Antiqua", false, true, '/'), Some(296));
    assert_eq!(measured_advance_styled("Trebuchet MS", false, true, 'f'), Some(401));
}

#[test]
fn unstyled_lookup_is_the_upright_table() {
    assert_eq!(measured_advance("Garamond", false, 'A'), Some(677));
    assert_eq!(measured_advance("Georgia", true, 'a'), measured_advance_styled("Georgia", true, false, 'a'));
}

#[test]
fn families_without_italic_tables_keep_upright_widths_for_italic() {
    // Existing families: italic shares the upright widths, as before.
    assert_eq!(measured_advance_styled("Verdana", false, true, 'W'), Some(989));
    assert_eq!(measured_advance_styled("Verdana", true, true, 'W'), Some(1128));
    assert_eq!(measured_advance_styled("Comic Sans MS", false, true, 'w'), measured_advance("Comic Sans MS", false, 'w'));
}

#[test]
fn string_widths_sum_to_powerpoints() {
    let sum = |f: &str, bold: bool, italic: bool, s: &str| -> u32 {
        s.chars().map(|c| u32::from(measured_advance_styled(f, bold, italic, c).unwrap_or_else(|| panic!("{f} {c:?}")))).sum()
    };
    assert_eq!(sum("Garamond", false, false, "Annual Report"), 5759);
    assert_eq!(sum("Garamond", false, true, "Annual Report"), 5145);
    assert_eq!(sum("Georgia", false, false, "Program Review"), 7299);
    assert_eq!(sum("Book Antiqua", false, false, "Lessons Learned"), 7397);
    assert_eq!(sum("Trebuchet MS", false, false, "Status"), 2749);
    assert_eq!(sum("Century Gothic", false, false, "Agenda"), 4041);
    assert_eq!(sum("Arial Rounded MT Bold", false, false, "Welcome"), 4480);
    assert_eq!(sum("Arial Rounded MT Bold", true, true, "Welcome"), 4480);
}

#[test]
fn substitute_face_advances_by_the_italic_table() {
    let face = FontDb::global().document_face("Garamond", "Italic");
    let Some(m) = MeasuredWidths::for_face_styled("Garamond", false, true, &face) else {
        // Garamond itself is installed: its own advances are right.
        return;
    };
    let upem = if face.upem.is_finite() && face.upem > 0.0 { face.upem } else { 1000.0 };
    assert!((m.advance('A', 0.0) - 760.0 / 1000.0 * upem).abs() < 1e-9);
    let up = MeasuredWidths::for_face("Garamond", false, &face).expect("same face, upright table");
    assert!((up.advance('A', 0.0) - 677.0 / 1000.0 * upem).abs() < 1e-9);
}
