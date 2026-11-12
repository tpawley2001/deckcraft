//! A missing "MS Sans Serif" / "Futura Bk BT" / "Futura Lt BT" is drawn by PowerPoint in Microsoft Sans Serif /
//! Century Gothic (and "New Century Schoolbook" in Cambria), so text in those families must use those measured advance widths.

use deckcraft_fonts::measured_advance;

const CHARS: &str = "AHWamo 1";

fn assert_alias(alias: &str, target: &str) {
    for bold in [false, true] {
        assert!(measured_advance(target, bold, 'A').is_some(), "{target} bold={bold} has no measured width for 'A'");
        for ch in CHARS.chars() {
            let want = measured_advance(target, bold, ch);
            assert_eq!(measured_advance(alias, bold, ch), want, "{alias} bold={bold} {ch:?} should use {target}'s width");
        }
    }
}

#[test]
fn ms_sans_serif_uses_microsoft_sans_serif_widths() {
    assert_alias("MS Sans Serif", "Microsoft Sans Serif");
    assert_alias("ms sans serif", "Microsoft Sans Serif");
}

#[test]
fn futura_bk_bt_uses_century_gothic_widths() {
    assert_alias("Futura Bk BT", "Century Gothic");
    assert_alias("FUTURA BK BT", "Century Gothic");
    assert_alias("Futura Lt BT", "Century Gothic");
}

#[test]
fn new_century_schoolbook_uses_cambria_widths() {
    assert_alias("New Century Schoolbook", "Cambria");
    assert_alias("new century schoolbook", "Cambria");
}

#[test]
fn other_names_are_not_aliased() {
    for name in ["Futura Md BT", "Futura", "MS Serif", "Microsoft Sans", "NewCenturySchlbk"] {
        assert_eq!(measured_advance(name, false, 'W'), None, "{name} must stay unmeasured");
    }
}
