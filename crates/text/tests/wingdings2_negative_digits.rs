//! Wingdings 2 codes measured against PowerPoint's PDF output: 0x75, 0x76 and 0x77 are the digits
//! 1, 2 and 3 in white on a solid black circle; 0xD2 is the heavy ballot X.

use deckcraft_text::map_symbol_bullet;

const MEASURED: [(u32, &str); 4] = [(0x75, "\u{2776}"), (0x76, "\u{2777}"), (0x77, "\u{2778}"), (0xd2, "\u{2718}")];

#[test]
fn wingdings2_negative_digits_and_ballot_x_bullets() {
    for (code, want) in MEASURED {
        for c in [code, 0xf000 | code] {
            let s = char::from_u32(c).map(String::from).unwrap_or_default();
            assert_eq!(map_symbol_bullet(&s, Some("Wingdings 2")), want, "Wingdings 2 U+{c:04X}");
        }
    }
}

#[test]
fn unmeasured_digit_codes_keep_the_fallback_dot() {
    for code in [0x78u32, 0xf078, 0x7e, 0xf07e] {
        let s = char::from_u32(code).map(String::from).unwrap_or_default();
        assert_eq!(map_symbol_bullet(&s, Some("Wingdings 2")), "\u{2022}", "Wingdings 2 U+{code:04X}");
    }
}

// The worker adds the run-path test here (see the task spec, step 4).
