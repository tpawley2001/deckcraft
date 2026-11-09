//! Measured advance widths (1/1000 em) for Palatino Linotype, Bookman Old Style, Monotype Corsiva and
//! Microsoft Sans Serif. Expected values were measured from the font `Widths` arrays of PDFs PowerPoint exported.

use deckcraft_fonts::{has_measured_widths, measured_advance, measured_advance_styled};

#[test]
fn every_family_has_a_table() {
    for f in ["Palatino Linotype", "Bookman Old Style", "Monotype Corsiva", "Microsoft Sans Serif", " palatino linotype "] {
        assert!(has_measured_widths(f), "{f}");
    }
}

/// (family, bold, italic, char, PowerPoint's advance).
#[test]
fn styled_advances() {
    let cases: &[(&str, bool, bool, char, u16)] = &[
        ("Palatino Linotype", false, false, ' ', 250),
        ("Palatino Linotype", false, false, 'N', 831),
        ("Palatino Linotype", false, false, '~', 500),
        ("Palatino Linotype", true, false, ' ', 250),
        ("Palatino Linotype", true, false, 'W', 1000),
        ("Palatino Linotype", true, false, 'y', 556),
        ("Palatino Linotype", false, true, ' ', 250),
        ("Palatino Linotype", false, true, 'N', 778),
        ("Palatino Linotype", false, true, '~', 500),
        ("Palatino Linotype", true, true, ' ', 250),
        ("Palatino Linotype", true, true, 'l', 333),
        ("Palatino Linotype", true, true, 'y', 556),
        ("Bookman Old Style", false, false, 'e', 520),
        ("Bookman Old Style", false, false, 'i', 300),
        ("Bookman Old Style", false, false, 'r', 440),
        ("Bookman Old Style", true, false, ' ', 340),
        ("Bookman Old Style", true, false, 'd', 640),
        ("Bookman Old Style", true, false, 'w', 800),
        ("Bookman Old Style", false, true, 'a', 620),
        ("Bookman Old Style", false, true, 'l', 280),
        ("Bookman Old Style", false, true, 'y', 600),
        ("Bookman Old Style", true, true, ' ', 340),
        ("Bookman Old Style", true, true, 'h', 700),
        ("Bookman Old Style", true, true, 'y', 600),
        ("Monotype Corsiva", false, false, ' ', 220),
        ("Monotype Corsiva", false, false, 'N', 700),
        ("Monotype Corsiva", false, false, 'z', 440),
        ("Microsoft Sans Serif", false, false, ' ', 266),
        ("Microsoft Sans Serif", false, false, 'O', 778),
        ("Microsoft Sans Serif", false, false, 'z', 500),
    ];
    for &(family, bold, italic, ch, want) in cases {
        assert_eq!(measured_advance_styled(family, bold, italic, ch), Some(want), "{family} bold={bold} italic={italic} {ch:?}");
    }
}

/// Palatino's italic widths differ from its upright ones (PowerPoint: 'A' 778 upright, 722 italic).
#[test]
fn palatino_italic_is_not_upright() {
    assert_eq!(measured_advance("Palatino Linotype", false, 'A'), Some(778));
    assert_eq!(measured_advance_styled("Palatino Linotype", false, true, 'A'), Some(722));
}

/// Characters PowerPoint never wrote for a face are not in its table.
#[test]
fn missing_characters_are_none() {
    assert_eq!(measured_advance_styled("Bookman Old Style", false, false, 'Q'), None);
}
