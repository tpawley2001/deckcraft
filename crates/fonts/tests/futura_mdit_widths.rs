//! A missing "Futura MdIt BT" is drawn by PowerPoint in Century Gothic (its PDF export embeds
//! Century Gothic for that text), so it takes Century Gothic's measured widths and glyph substitutes.

use deckcraft_fonts::{measured_advance, substitutes};

#[test]
fn futura_mdit_bt_uses_century_gothic_widths() {
    for name in ["Futura MdIt BT", "futura mdit bt"] {
        for bold in [false, true] {
            for ch in "AHWamo 1".chars() {
                let want = measured_advance("Century Gothic", bold, ch);
                assert!(want.is_some(), "Century Gothic bold={bold} has no width for {ch:?}");
                assert_eq!(measured_advance(name, bold, ch), want, "{name:?} bold={bold} {ch:?}");
            }
        }
    }
}

#[test]
fn futura_mdit_bt_takes_century_gothic_substitutes() {
    assert_eq!(substitutes("Futura MdIt BT"), substitutes("Century Gothic"));
}
