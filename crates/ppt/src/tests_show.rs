//! Custom shows (`NamedShowsContainer`, [MS-PPT] 2.6.2) and Set Up Slide Show settings
//! (`SlideShowDocInfoAtom`, 2.6.1) read from the document container.
#![allow(clippy::unwrap_used)]

use deckcraft_model::ShowSettings;

use super::super::{SLIDE_ID, le32, utf16};
use super::file_with;
use crate::doc::rt;
use crate::record::build::{atom, container};

fn import(extra: &[Vec<u8>]) -> deckcraft_model::Presentation {
    crate::import(&file_with(extra, &[])).unwrap()
}

fn show(name: Option<&str>, slides: Option<&[u32]>) -> Vec<u8> {
    let mut kids = vec![];
    kids.extend(name.map(|n| atom(rt::CSTRING, 0, &utf16(n))));
    kids.extend(slides.map(|s| atom(0x0412, 0, &le32(s))));
    container(0x0411, 0, &kids)
}

/// A `SlideShowDocInfoAtom` (80 bytes).
fn doc_info(restart: i32, start: i16, end: i16, named: &str, flags: u16) -> Vec<u8> {
    let mut b = vec![0u8; 4];
    b.extend_from_slice(&restart.to_le_bytes());
    b.extend_from_slice(&start.to_le_bytes());
    b.extend_from_slice(&end.to_le_bytes());
    let mut name = utf16(named);
    name.resize(64, 0);
    b.extend_from_slice(&name);
    b.extend_from_slice(&flags.to_le_bytes());
    b.extend_from_slice(&[0, 0]);
    assert_eq!(b.len(), 80);
    atom(0x0401, 0, &b)
}

/// Guard: no records, no custom shows and default settings.
#[test]
fn defaults_without_records() {
    let p = import(&[]);
    assert!(p.custom_shows.is_empty());
    assert_eq!(p.show, ShowSettings::default());
}

#[test]
fn named_shows_become_custom_shows() {
    let shows = container(
        0x0410,
        0,
        &[
            show(Some("Short"), Some(&[SLIDE_ID])),
            // 999 is not a slide of the deck: ignored.
            show(Some("Ghost"), Some(&[999, SLIDE_ID, SLIDE_ID])),
            show(Some("Empty"), None),
            show(None, Some(&[SLIDE_ID])),
            show(Some("Short"), Some(&[])),
        ],
    );
    let p = import(&[shows]);
    let id = p.slides[0].id;
    let got: Vec<(String, Vec<_>)> = p.custom_shows.iter().map(|s| (s.name.clone(), s.slides.clone())).collect();
    assert_eq!(got, vec![("Short".into(), vec![id]), ("Ghost".into(), vec![id, id]), ("Empty".into(), vec![])]);
}

#[test]
fn a_kiosk_loop_without_animation_or_narration() {
    // fAutoAdvance clear, fWillSkipBuilds, fKioskMode, fWillSkipNarration, fLoopContinuously.
    let p = import(&[doc_info(45_000, 0, 0, "", 0b1110_0010)]);
    let s = &p.show;
    assert_eq!(s.show_type, "kiosk");
    assert_eq!(s.kiosk_restart_ms, Some(45_000));
    assert!(s.loop_until_esc && s.without_animation && s.without_narration && !s.use_timings);
    assert_eq!((s.range, s.custom_show.clone()), (None, None));
}

#[test]
fn a_browsed_range_with_timings() {
    // fAutoAdvance, fUseSlideRange, fDocUseNamedShow (ignored under a range), fBrowseMode, fHideScrollBar.
    let p = import(&[doc_info(0, 2, 5, "Short", 0x0100 | 0b0001_1101)]);
    let s = &p.show;
    assert_eq!(s.show_type, "browsed");
    assert!(s.use_timings && !s.loop_until_esc);
    assert_eq!(s.range, Some((2, 5)));
    assert_eq!(s.custom_show, None);
    assert_eq!(s.browse_scrollbar, Some(false));
    assert_eq!(s.kiosk_restart_ms, None);
}

#[test]
fn a_named_show_and_bad_ranges() {
    let p = import(&[doc_info(0, 0, 0, "Short", 0b0000_1001)]);
    assert_eq!((p.show.show_type.as_str(), p.show.custom_show.as_deref(), p.show.range), ("speaker", Some("Short"), None));
    // A range with start > end, or a zero bound, is no range.
    for (a, b) in [(5, 2), (0, 3)] {
        assert_eq!(import(&[doc_info(0, a, b, "", 0b0000_0101)]).show.range, None, "{a}..{b}");
    }
}

#[test]
fn a_short_atom_is_ignored() {
    let p = import(&[atom(0x0401, 0, &[0xFF; 40])]);
    assert_eq!(p.show, ShowSettings::default());
}
