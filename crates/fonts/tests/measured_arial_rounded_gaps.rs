//! PowerPoint's advance widths for Arial Rounded MT Bold characters the measured table was missing
//! (read from PDFs PowerPoint exported; 1/1000 em).

const CASES: &[(char, u16)] = &[
    ('\u{0024}', 594),
    ('\u{005b}', 354),
    ('\u{005d}', 354),
    ('\u{00e6}', 927),
    ('\u{00e9}', 594),
    ('\u{00f8}', 604),
    ('\u{2013}', 500),
    ('\u{2018}', 313),
    ('\u{2019}', 313),
    ('\u{201c}', 458),
    ('\u{201d}', 458),
    ('\u{2022}', 354),
];

#[test]
fn arial_rounded_table_covers_the_missing_characters() {
    let mut wrong = Vec::new();
    for &(ch, want) in CASES {
        for bold in [false, true] {
            let got = deckcraft_fonts::measured_advance_styled("Arial Rounded MT Bold", bold, false, ch);
            if got != Some(want) {
                wrong.push(format!("bold={bold} {ch:?}: {got:?}, want {want}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn existing_values_unchanged() {
    let a = deckcraft_fonts::measured_advance("Arial Rounded MT Bold", false, 'A');
    assert!(a.is_some());
    assert_eq!(deckcraft_fonts::measured_advance("Arial Rounded MT Bold", true, 'A'), a);
}
