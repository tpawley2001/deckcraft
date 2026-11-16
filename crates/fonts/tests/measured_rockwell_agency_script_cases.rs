//! Exhaustive PowerPoint PDF advance-width observations for D0539.

use deckcraft_fonts::{has_measured_widths, measured_advance, measured_advance_styled};

#[test]
fn agency_fb_regular_observations() {
    let cases = &[
        (' ', 196),
        ('(', 263),
        (')', 263),
        (',', 166),
        ('-', 295),
        ('.', 166),
        ('1', 203),
        ('2', 390),
        ('3', 422),
        ('4', 383),
        ('5', 411),
        ('6', 424),
        ('A', 400),
        ('B', 425),
        ('C', 425),
        ('D', 434),
        ('E', 357),
        ('F', 340),
        ('G', 430),
        ('H', 442),
        ('I', 199),
        ('L', 337),
        ('M', 500),
        ('N', 437),
        ('O', 445),
        ('P', 410),
        ('R', 427),
        ('S', 418),
        ('U', 439),
        ('V', 390),
        ('W', 548),
        ('a', 375),
        ('b', 379),
        ('c', 369),
        ('d', 377),
        ('e', 373),
        ('f', 238),
        ('g', 377),
        ('h', 378),
        ('i', 178),
        ('j', 178),
        ('k', 335),
        ('l', 178),
        ('m', 583),
        ('n', 378),
        ('o', 379),
        ('p', 377),
        ('q', 377),
        ('r', 331),
        ('s', 359),
        ('t', 254),
        ('u', 378),
        ('v', 347),
        ('w', 505),
        ('x', 331),
        ('y', 347),
        ('z', 320),
    ];
    for bold in [false] {
        for &(ch, width) in cases {
            assert_eq!(measured_advance("Agency FB", bold, ch), Some(width), "bold={bold} {ch:?}");
            assert_eq!(measured_advance_styled("Agency FB", bold, true, ch), Some(width), "italic bold={bold} {ch:?}");
        }
    }
}

#[test]
fn agency_fb_bold_observations() {
    let cases = &[
        (' ', 206),
        ('&', 488),
        ('-', 308),
        ('.', 184),
        ('1', 235),
        ('2', 441),
        ('3', 460),
        ('4', 455),
        ('A', 451),
        ('B', 465),
        ('C', 466),
        ('E', 395),
        ('G', 469),
        ('H', 475),
        ('I', 210),
        ('L', 368),
        ('N', 479),
        ('O', 477),
        ('P', 450),
        ('R', 461),
        ('S', 457),
        ('T', 390),
        ('V', 445),
        ('a', 398),
        ('b', 409),
        ('c', 399),
        ('d', 408),
        ('e', 400),
        ('f', 258),
        ('g', 408),
        ('h', 409),
        ('i', 196),
        ('j', 196),
        ('k', 377),
        ('l', 196),
        ('m', 624),
        ('n', 409),
        ('o', 406),
        ('p', 408),
        ('q', 408),
        ('r', 374),
        ('s', 388),
        ('t', 275),
        ('u', 409),
        ('v', 389),
        ('w', 543),
        ('x', 380),
        ('y', 389),
    ];
    for bold in [true] {
        for &(ch, width) in cases {
            assert_eq!(measured_advance("Agency FB", bold, ch), Some(width), "bold={bold} {ch:?}");
            assert_eq!(measured_advance_styled("Agency FB", bold, true, ch), Some(width), "italic bold={bold} {ch:?}");
        }
    }
}

#[test]
fn rockwell_bold_observations() {
    let cases = &[
        (' ', 250),
        ('%', 927),
        (',', 354),
        ('-', 344),
        ('0', 552),
        ('1', 552),
        ('2', 552),
        ('3', 552),
        ('4', 552),
        ('5', 552),
        ('6', 552),
        ('7', 552),
        ('8', 552),
        ('9', 552),
        ('A', 698),
        ('B', 698),
        ('C', 781),
        ('D', 802),
        ('E', 667),
        ('F', 646),
        ('G', 844),
        ('I', 427),
        ('M', 1042),
        ('N', 792),
        ('P', 667),
        ('S', 531),
        ('T', 677),
        ('U', 677),
        ('W', 990),
        ('Y', 698),
        ('a', 583),
        ('c', 563),
        ('d', 625),
        ('e', 573),
        ('g', 625),
        ('h', 625),
        ('i', 354),
        ('l', 354),
        ('m', 990),
        ('n', 625),
        ('o', 573),
        ('p', 625),
        ('r', 448),
        ('s', 510),
        ('t', 344),
        ('u', 625),
        ('v', 573),
        ('w', 813),
        ('x', 563),
        ('y', 594),
        ('z', 531),
    ];
    for bold in [true] {
        for &(ch, width) in cases {
            assert_eq!(measured_advance("Rockwell", bold, ch), Some(width), "bold={bold} {ch:?}");
            assert_eq!(measured_advance_styled("Rockwell", bold, true, ch), Some(width), "italic bold={bold} {ch:?}");
        }
    }
}

#[test]
fn brush_script_mt_observations() {
    let cases = &[
        (' ', 281),
        ('.', 333),
        ('A', 635),
        ('B', 552),
        ('C', 604),
        ('D', 646),
        ('F', 563),
        ('J', 375),
        ('L', 594),
        ('N', 573),
        ('O', 573),
        ('a', 406),
        ('c', 292),
        ('e', 292),
        ('f', 271),
        ('g', 385),
        ('h', 365),
        ('i', 229),
        ('k', 365),
        ('l', 229),
        ('m', 552),
        ('n', 365),
        ('o', 313),
        ('r', 292),
        ('t', 250),
        ('u', 385),
    ];
    for bold in [false, true] {
        for &(ch, width) in cases {
            assert_eq!(measured_advance("Brush Script MT", bold, ch), Some(width), "bold={bold} {ch:?}");
            assert_eq!(measured_advance_styled("Brush Script MT", bold, true, ch), Some(width), "italic bold={bold} {ch:?}");
        }
    }
}

#[test]
fn script_mt_bold_observations() {
    let cases = &[
        (' ', 250),
        (')', 479),
        ('+', 667),
        ('-', 327),
        ('H', 885),
        ('L', 635),
        ('l', 323),
    ];
    for bold in [false, true] {
        for &(ch, width) in cases {
            assert_eq!(measured_advance("Script MT Bold", bold, ch), Some(width), "bold={bold} {ch:?}");
            assert_eq!(measured_advance_styled("Script MT Bold", bold, true, ch), Some(width), "italic bold={bold} {ch:?}");
        }
    }
}

#[test]
fn family_coverage_and_regular_rockwell() {
    for family in ["Rockwell", "Agency FB", "Brush Script MT", "Script MT Bold"] {
        assert!(has_measured_widths(family), "{family}");
        assert_eq!(measured_advance(family, false, '\u{10ffff}'), None);
        assert_eq!(measured_advance(family, true, '\u{10ffff}'), None);
    }
    assert_eq!(measured_advance("Rockwell", false, 'B'), Some(583));
    assert_eq!(measured_advance("Rockwell", false, 'D'), Some(729));
}
