//! PowerPoint keeps a closing bracket and an opening bracket that follows it directly (`)(`) on one
//! line when `latinLnBrk` is off: "(§75.19(c)(1)(iv)(C))" moves to the next line whole (measured
//! from PowerPoint's PDF of a real deck, two paragraphs agree). UAX #14 (LB31) breaks between them.

use super::break_opportunities;

#[test]
fn no_break_between_close_and_open_paren() {
    // ( § 7 5 . 1 9 ( c ) ( 1 ) ( i v ) ( C ) ) ; allowed[i] = a line may start at char i.
    let (allowed, _) = break_opportunities("(§75.19(c)(1)(iv)(C))", false);
    for i in [10, 13, 17] {
        assert!(!allowed[i], "break before '(' at {i}: {allowed:?}");
    }
}

#[test]
fn no_break_between_close_and_open_square_bracket() {
    // Unverified: most likely (same bracket family as the measured `)(`).
    let (allowed, _) = break_opportunities("a[1][2]", false);
    assert!(!allowed[4], "a[1][2]: {allowed:?}");
    let (allowed, _) = break_opportunities("f(x)[0]", false);
    assert!(!allowed[4], "f(x)[0]: {allowed:?}");
}

#[test]
fn guards_spaces_and_latin_break_keep_their_breaks() {
    let (allowed, _) = break_opportunities("a) (b", false);
    assert!(allowed[3], "break after the space: {allowed:?}");
    let (allowed, _) = break_opportunities("(c)(1)", true);
    assert!(allowed[3], "latinLnBrk keeps the Unicode break: {allowed:?}");
}
