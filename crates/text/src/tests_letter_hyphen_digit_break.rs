//! A hyphen-minus between a letter and a digit ends the line, as PowerPoint wraps "CP-526,555" into
//! "CP-" and "526,555" (measured from Microsoft 365 PowerPoint PDFs of 32 real decks: "NASA-STD-" /
//! "8719.8", "FW-" / "300", "Y-" / "12", "e-" / "2DEG", "radon-" / "222"), although UAX #14 (LB25,
//! HY × NU) keeps a hyphen with the digit after it.

use super::break_opportunities;

/// `allowed[i]` is a break before char `i`.
fn breaks_before(text: &str, latin_break: bool) -> Vec<usize> {
    let (allowed, _) = break_opportunities(text, latin_break);
    (1..text.chars().count()).filter(|i| allowed[*i]).collect()
}

#[test]
fn a_hyphen_between_a_letter_and_a_digit_breaks_after_the_hyphen() {
    for latin in [false, true] {
        for (text, at) in [
            ("CP-526,555", vec![3]),
            ("NASA-STD-8719.8", vec![5, 9]),
            ("x-7", vec![2]),
            ("PSI-6", vec![4]),
            ("e-2DEG", vec![2]),
            ("1998-1999", vec![5]),
        ] {
            let got = breaks_before(text, latin);
            for i in at {
                assert!(got.contains(&i), "{text:?} (latinLnBrk {latin}): no break before char {i}, breaks {got:?}");
            }
        }
    }
}

#[test]
fn hyphens_after_spaces_and_punctuation_keep_their_rules() {
    // Guards (pass today): the space before "-5" breaks, a hyphen after "(" does not.
    assert!(breaks_before("a -5", false).contains(&2), "a -5");
    assert!(!breaks_before("(-5)", false).contains(&2), "(-5)");
    assert!(breaks_before("-5", false).is_empty(), "-5");
}
