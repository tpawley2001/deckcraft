//! PowerPoint's advance widths for Rockwell Bold, Agency FB, Brush Script MT and Script MT Bold
//! (read from the font `Widths` arrays of PDFs PowerPoint exported; 1/1000 em).

const CASES: &[(&str, bool, char, u16)] = &[
    ("Agency FB", false, '\u{0020}', 196),
    ("Agency FB", false, '\u{0043}', 425),
    ("Agency FB", false, '\u{0055}', 439),
    ("Agency FB", false, '\u{006c}', 178),
    ("Agency FB", true, '\u{0020}', 206),
    ("Agency FB", true, '\u{0047}', 469),
    ("Agency FB", true, '\u{0062}', 409),
    ("Agency FB", true, '\u{006e}', 409),
    ("Rockwell", true, '\u{0020}', 250),
    ("Rockwell", true, '\u{0038}', 552),
    ("Rockwell", true, '\u{0050}', 667),
    ("Rockwell", true, '\u{0069}', 354),
    ("Brush Script MT", false, '\u{0020}', 281),
    ("Brush Script MT", false, '\u{0046}', 563),
    ("Brush Script MT", false, '\u{0063}', 292),
    ("Brush Script MT", false, '\u{006b}', 365),
    ("Script MT Bold", false, '\u{0020}', 250),
    ("Script MT Bold", false, '\u{0029}', 479),
    ("Script MT Bold", false, '\u{002b}', 667),
    ("Script MT Bold", false, '\u{002d}', 327),
];

#[test]
fn measured_widths_for_the_new_families() {
    let mut wrong = Vec::new();
    for &(family, bold, ch, want) in CASES {
        let got = deckcraft_fonts::measured_advance(family, bold, ch);
        if got != Some(want) {
            wrong.push(format!("{family} bold={bold} {ch:?}: {got:?}, want {want}"));
        }
    }
    assert!(wrong.is_empty(), "{} of {} wrong:\n{}", wrong.len(), CASES.len(), wrong.join("\n"));
}

#[test]
fn rockwell_bold_is_wider_than_regular() {
    assert_eq!(deckcraft_fonts::measured_advance("Rockwell", false, 'B'), Some(583));
    assert_eq!(deckcraft_fonts::measured_advance("Rockwell", true, 'B'), Some(698));
    for family in ["Agency FB", "Brush Script MT", "Script MT Bold"] {
        assert!(deckcraft_fonts::has_measured_widths(family), "{family}");
    }
}
