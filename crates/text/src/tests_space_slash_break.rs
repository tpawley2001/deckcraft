//! PowerPoint lets a line start with `/` right after a space: "script in the /home /xmclimate/DIR.utl"
//! wraps as "... in the /home" | "/xmclimate/DIR.utl", and "GET /cneaf/..." as "GET" | "/cneaf/..."
//! (measured from PowerPoint's PDF output of real decks). UAX #14 (LB13) forbids a break before `/`
//! even after spaces, which moved "the /home /" to the next line as one unit.

use super::break_opportunities;

const PATH: &str = "the /home /xmclimate/DIR.utl";

#[test]
fn a_line_may_start_at_a_slash_after_a_space() {
    for latin_break in [false, true] {
        let (allowed, _) = break_opportunities(PATH, latin_break);
        for i in [4, 10] {
            assert!(allowed[i], "latinLnBrk={latin_break}: a line may start at the '/' at {i}: {allowed:?}");
        }
    }
}

#[test]
fn a_slash_inside_a_word_still_does_not_break() {
    let (allowed, _) = break_opportunities(PATH, false);
    assert!(!allowed[20], "no break after/before the '/' inside xmclimate/DIR: {allowed:?}");
    assert!(!allowed[21], "no break after the '/' inside xmclimate/DIR: {allowed:?}");
}

#[test]
fn a_no_break_space_keeps_the_slash_attached() {
    let (allowed, _) = break_opportunities("a\u{A0}/b", false);
    assert!(!allowed[2], "U+00A0 before '/': {allowed:?}");
}
