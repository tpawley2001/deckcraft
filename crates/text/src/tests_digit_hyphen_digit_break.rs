//! A hyphen-minus between two digits ends the line, as PowerPoint wraps "1998-1999" into "1998-" and
//! "1999" (measured from Microsoft 365 PowerPoint PDFs of 65 real decks: "EPA-HQ-OAR-2003-" / "0076",
//! "281-" / "483-0304", "0.15-" / "0.56)", "T4000-" / "1006CY"), although UAX #14 (LB25, HY × NU)
//! keeps a hyphen with the digit after it.

use super::break_opportunities;

/// `allowed[i]` is a break before char `i`.
fn breaks_before(text: &str, latin_break: bool) -> Vec<usize> {
    let (allowed, _) = break_opportunities(text, latin_break);
    (1..text.chars().count()).filter(|i| allowed[*i]).collect()
}

#[test]
fn a_hyphen_between_digits_breaks_after_the_hyphen() {
    for latin in [false, true] {
        for (text, at) in [
            ("1998-1999", vec![5]),
            ("281-483-0304", vec![4, 8]),
            ("0.15-0.56", vec![5]),
            ("T4000-1006CY", vec![6]),
            ("EPA-HQ-OAR-2003-0076", vec![16]),
        ] {
            let got = breaks_before(text, latin);
            for i in at {
                assert!(got.contains(&i), "{text:?} (latinLnBrk {latin}): no break before char {i}, breaks {got:?}");
            }
        }
    }
}

#[test]
fn the_letter_hyphens_still_break() {
    // "EPA-|HQ-|OAR-2003-0076": hyphens between letters keep their UAX #14 breaks.
    let got = breaks_before("EPA-HQ-OAR-2003-0076", false);
    for i in [4, 7] {
        assert!(got.contains(&i), "no break before char {i}: {got:?}");
    }
}

#[test]
fn other_hyphens_before_digits_are_unchanged() {
    // Guards (pass today): a hyphen after a letter before a digit, and a leading hyphen.
    for text in ["x-7", "PSI-6"] {
        let got = breaks_before(text, false);
        assert!(!got.contains(&(text.find('-').unwrap() + 1)), "{text:?}: {got:?}");
    }
    assert!(breaks_before("-5", false).is_empty(), "-5");
}
