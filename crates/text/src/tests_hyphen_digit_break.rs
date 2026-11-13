//! A hyphen-minus between a space and a digit ends the line, as PowerPoint wraps "9/1/87 -7/4/94"
//! into "9/1/87 -" and "7/4/94" (measured from PowerPoint's PDF of a real deck: four table cells
//! agree), although UAX #14 (LB25) keeps a hyphen with the digit after it.

use super::break_opportunities;

#[test]
fn a_spaced_hyphen_before_a_digit_breaks_after_the_hyphen() {
    // Chars: 9 / 1 / 8 7 ' ' - 7 / 4 / 9 4; `allowed[i]` is a break before char i.
    let (allowed, _) = break_opportunities("9/1/87 -7/4/94", false);
    assert!(allowed[8], "no break between '-' and '7': {allowed:?}");
    assert!(allowed[7], "the break after the space is kept: {allowed:?}");
    let (allowed, _) = break_opportunities("from 12/1/91 -12/28/99", false);
    assert!(allowed[14], "no break between '-' and '1': {allowed:?}");
}

#[test]
fn other_hyphens_are_unchanged() {
    // Guards: a hyphen after punctuation before a digit stays with the digit, and a hyphen
    // between letters breaks. (A hyphen after a letter before a digit, "x-7", now breaks like
    // PowerPoint: see `tests_letter_hyphen_digit_break.rs`.)
    let (allowed, _) = break_opportunities("(-5)", false);
    assert!(!allowed[2], "(-5): {allowed:?}");
    let (allowed, _) = break_opportunities("a-b", false);
    assert!(allowed[2], "a-b: {allowed:?}");
}
