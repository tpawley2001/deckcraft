//! PowerPoint's advance widths for characters the measured tables were missing (read from the
//! font `Widths` arrays of PDFs PowerPoint exported; 1/1000 em).

const CASES: &[(&str, bool, bool, char, u16)] = &[
    ("Tahoma", true, false, '\u{0024}', 637),
    ("Tahoma", true, false, '\u{005f}', 637),
    ("Comic Sans MS", false, false, '\u{005c}', 550),
    ("Comic Sans MS", false, false, '\u{005e}', 581),
    ("Arial Narrow", false, false, '\u{0027}', 157),
    ("Arial Narrow", false, false, '\u{002a}', 319),
    ("Verdana", true, false, '\u{0021}', 402),
    ("Verdana", true, false, '\u{0022}', 587),
    ("Book Antiqua", true, false, '\u{0021}', 278),
    ("Book Antiqua", true, false, '\u{0024}', 500),
    ("Comic Sans MS", true, false, '\u{002a}', 530),
    ("Comic Sans MS", true, false, '\u{003e}', 610),
    ("Tahoma", false, false, '\u{005c}', 382),
    ("Tahoma", false, false, '\u{00a9}', 929),
    ("Palatino Linotype", true, false, '\u{0025}', 889),
    ("Palatino Linotype", true, false, '\u{002b}', 500),
    ("Copperplate Gothic Bold", false, false, '\u{0025}', 883),
    ("Copperplate Gothic Bold", false, false, '\u{0026}', 773),
    ("Arial Black", false, false, '\u{0024}', 667),
    ("Arial Black", false, false, '\u{0026}', 889),
    ("Arial Narrow", true, false, '\u{0022}', 389),
    ("Arial Narrow", true, false, '\u{0027}', 195),
    ("Garamond", true, false, '\u{0023}', 667),
    ("Garamond", true, false, '\u{0024}', 469),
    ("Bookman Old Style", true, false, '\u{002b}', 600),
    ("Bookman Old Style", true, false, '\u{002c}', 340),
    ("Century Gothic", true, false, '\u{0021}', 280),
    ("Century Gothic", true, false, '\u{0024}', 560),
    ("Cambria", false, false, '\u{0025}', 890),
    ("Cambria", false, false, '\u{0026}', 688),
    ("Impact", false, false, '\u{0027}', 185),
    ("Impact", false, false, '\u{0058}', 482),
    ("Book Antiqua", true, true, '\u{0021}', 333),
    ("Book Antiqua", true, true, '\u{0024}', 500),
    ("Georgia", true, false, '\u{0037}', 554),
    ("Georgia", true, false, '\u{0055}', 833),
    ("Garamond", false, true, '\u{0028}', 271),
    ("Garamond", false, true, '\u{0048}', 771),
    ("Bookman Old Style", false, false, '\u{0020}', 320),
    ("Bookman Old Style", false, false, '\u{0024}', 620),
    ("Georgia", false, true, '\u{003a}', 384),
    ("Georgia", false, true, '\u{0042}', 654),
    ("Trebuchet MS", true, false, '\u{0026}', 706),
    ("Trebuchet MS", true, false, '\u{002f}', 390),
    ("Lucida Console", false, false, '\u{0021}', 603),
    ("Lucida Console", false, false, '\u{0022}', 603),
    ("Franklin Gothic Medium", false, false, '\u{0028}', 293),
    ("Franklin Gothic Medium", false, false, '\u{0029}', 293),
    ("Cambria", true, false, '\u{0030}', 573),
    ("Cambria", true, false, '\u{0031}', 592),
    ("Century Gothic", false, false, '\u{0026}', 757),
    ("Century Gothic", false, false, '\u{002b}', 606),
    ("Lucida Sans Unicode", false, false, '\u{0025}', 668),
    ("Lucida Sans Unicode", false, false, '\u{002a}', 482),
    ("Garamond", false, false, '\u{005a}', 656),
    ("Garamond", false, false, '\u{005b}', 271),
    ("Book Antiqua", false, true, '\u{0030}', 500),
    ("Book Antiqua", false, true, '\u{0035}', 500),
    ("Microsoft Sans Serif", false, false, '\u{0024}', 556),
    ("Microsoft Sans Serif", false, false, '\u{0054}', 611),
    ("Trebuchet MS", false, true, '\u{002f}', 524),
    ("Trebuchet MS", false, true, '\u{004e}', 638),
    ("Bookman Old Style", true, true, '\u{0022}', 380),
    ("Bookman Old Style", true, true, '\u{0028}', 260),
    ("Century Gothic", true, true, '\u{0030}', 560),
    ("Century Gothic", true, true, '\u{0031}', 560),
    ("Palatino Linotype", false, false, '\u{0022}', 371),
    ("Palatino Linotype", false, false, '\u{002a}', 389),
    ("Century Gothic", false, true, '\u{0021}', 295),
    ("Century Gothic", false, true, '\u{0026}', 757),
    ("Georgia", true, true, '\u{002a}', 482),
    ("Georgia", true, true, '\u{003f}', 548),
    ("Footlight MT Light", false, false, '\u{0035}', 552),
    ("Footlight MT Light", false, false, '\u{0036}', 552),
    ("Bookman Old Style", false, true, '\u{0063}', 480),
    ("Bookman Old Style", false, true, '\u{0067}', 560),
    ("Trebuchet MS", false, false, '\u{004b}', 576),
    ("Century Schoolbook", false, false, '\u{002c}', 278),
    ("Century Schoolbook", false, false, '\u{0041}', 722),
    ("Monotype Corsiva", false, false, '\u{0056}', 640),
    ("Georgia", false, false, '\u{002a}', 472),
    ("Lucida Handwriting", false, false, '\u{0046}', 613),
    ("Book Antiqua", false, false, '\u{0022}', 371),
    ("Book Antiqua", false, false, '\u{0027}', 208),
    ("Century Schoolbook", true, false, '\u{0047}', 815),
    ("Rockwell", false, false, '\u{0020}', 250),
    ("Rockwell", false, false, '\u{0026}', 677),
    ("Segoe UI", false, false, '\u{002b}', 684),
    ("Segoe UI", false, false, '\u{003d}', 684),
    ("Gill Sans MT", false, false, '\u{004d}', 781),
    ("Lucida Sans", true, false, '\u{003f}', 497),
    ("Lucida Sans", true, false, '\u{0048}', 780),
    ("Lucida Sans", false, false, '\u{0024}', 632),
    ("Lucida Sans", false, false, '\u{0025}', 668),
    ("Lucida Sans", true, true, '\u{004e}', 762),
    ("Verdana", false, false, '\u{00a7}', 636),
];

#[test]
fn measured_tables_cover_the_missing_characters() {
    let mut wrong = Vec::new();
    for &(family, bold, italic, ch, want) in CASES {
        let got = deckcraft_fonts::measured_advance_styled(family, bold, italic, ch);
        if got != Some(want) {
            wrong.push(format!("{family} bold={bold} italic={italic} {ch:?}: {got:?}, want {want}"));
        }
    }
    assert!(wrong.is_empty(), "{} of {} wrong:\n{}", wrong.len(), CASES.len(), wrong.join("\n"));
}

#[test]
fn existing_values_unchanged() {
    // Values already in the tables before this change must not move.
    assert_eq!(deckcraft_fonts::measured_advance_styled("Lucida Sans", false, false, 'A'), Some(690));
    assert_eq!(deckcraft_fonts::measured_advance_styled("Tahoma", true, false, ' '), deckcraft_fonts::measured_advance("Tahoma", true, ' '));
}
