//! Regression cases for additional advances measured from PowerPoint PDF Widths arrays.

#[test]
fn tahoma_bold_missing_advances() {
    let cases = [('$', 637), ('_', 637), ('©', 929), ('°', 520), ('º', 539), ('½', 1128), ('Ø', 770), ('á', 599), ('ï', 302)];
    for (ch, width) in cases {
        assert_eq!(deckcraft_fonts::measured_advance_styled("Tahoma", true, false, ch), Some(width), "Tahoma bold=true italic=false {ch:?}",);
    }
}

#[test]
fn comic_sans_regular_missing_advances() {
    let cases = [
        ('\\', 550),
        ('^', 581),
        ('©', 795),
        ('±', 480),
        ('µ', 520),
        ('·', 249),
        ('É', 625),
        ('×', 480),
        ('Ø', 798),
        ('è', 548),
        ('ë', 548),
        ('÷', 480),
        ('ü', 520),
    ];
    for (ch, width) in cases {
        assert_eq!(
            deckcraft_fonts::measured_advance_styled("Comic Sans MS", false, false, ch),
            Some(width),
            "Comic Sans MS bold=false italic=false {ch:?}",
        );
    }
}

#[test]
fn arial_narrow_regular_missing_advances() {
    let cases = [('\'', 157), ('*', 319), ('+', 479), ('@', 832), ('Z', 501), ('{', 274), ('|', 213), ('}', 274), ('ö', 456)];
    for (ch, width) in cases {
        assert_eq!(
            deckcraft_fonts::measured_advance_styled("Arial Narrow", false, false, ch),
            Some(width),
            "Arial Narrow bold=false italic=false {ch:?}",
        );
    }
}

#[test]
fn verdana_bold_missing_advances() {
    let cases = [('!', 402), ('"', 587), ('*', 711), ('|', 543), ('§', 711)];
    for (ch, width) in cases {
        assert_eq!(deckcraft_fonts::measured_advance_styled("Verdana", true, false, ch), Some(width), "Verdana bold=true italic=false {ch:?}",);
    }
}

#[test]
fn book_antiqua_bold_missing_advances() {
    let cases = [
        ('!', 278),
        ('$', 500),
        ('&', 833),
        ('*', 444),
        ('+', 606),
        ('=', 606),
        ('>', 606),
        ('?', 444),
        ('@', 747),
        ('U', 778),
        ('V', 778),
        ('X', 667),
        ('Y', 667),
        ('z', 500),
        ('~', 606),
    ];
    for (ch, width) in cases {
        assert_eq!(
            deckcraft_fonts::measured_advance_styled("Book Antiqua", true, false, ch),
            Some(width),
            "Book Antiqua bold=true italic=false {ch:?}",
        );
    }
}

#[test]
fn comic_sans_bold_missing_advances() {
    let cases = [('*', 530), ('>', 610), ('´', 556), ('Ó', 798), ('×', 610), ('Ø', 798), ('ã', 556), ('ç', 514), ('ü', 520)];
    for (ch, width) in cases {
        assert_eq!(
            deckcraft_fonts::measured_advance_styled("Comic Sans MS", true, false, ch),
            Some(width),
            "Comic Sans MS bold=true italic=false {ch:?}",
        );
    }
}

#[test]
fn tahoma_regular_missing_advances() {
    let cases = [('\\', 382), ('©', 929), ('Ø', 708), ('å', 525), ('ø', 543)];
    for (ch, width) in cases {
        assert_eq!(deckcraft_fonts::measured_advance_styled("Tahoma", false, false, ch), Some(width), "Tahoma bold=false italic=false {ch:?}",);
    }
}

#[test]
fn palatino_bold_missing_advances() {
    let cases = [
        ('%', 889),
        ('+', 500),
        ('1', 500),
        ('5', 500),
        ('6', 500),
        ('7', 500),
        ('9', 500),
        ('<', 500),
        ('=', 500),
        ('>', 500),
        ('?', 444),
        ('@', 697),
        ('A', 778),
        ('B', 661),
        ('C', 722),
        ('G', 833),
        ('I', 389),
        ('J', 389),
        ('O', 833),
        ('T', 667),
        ('U', 778),
        ('Y', 667),
        ('×', 500),
    ];
    for (ch, width) in cases {
        assert_eq!(
            deckcraft_fonts::measured_advance_styled("Palatino Linotype", true, false, ch),
            Some(width),
            "Palatino Linotype bold=true italic=false {ch:?}",
        );
    }
}

#[test]
fn copperplate_gothic_bold_missing_advances() {
    let cases = [
        ('%', 883),
        ('&', 773),
        ('(', 333),
        (')', 333),
        ('+', 767),
        (',', 307),
        ('-', 222),
        ('.', 307),
        ('0', 713),
        ('1', 713),
        ('2', 713),
        ('3', 713),
        ('4', 713),
        ('5', 713),
        ('7', 713),
        ('8', 713),
        ('9', 713),
        (';', 307),
        ('?', 488),
        ('B', 806),
        ('C', 839),
        ('E', 760),
        ('F', 728),
        ('G', 858),
        ('H', 858),
        ('J', 604),
        ('K', 802),
        ('L', 708),
        ('M', 966),
        ('O', 855),
        ('Q', 855),
        ('R', 809),
        ('T', 674),
        ('U', 816),
        ('V', 770),
        ('W', 1128),
        ('Y', 713),
        ('d', 704),
        ('f', 609),
        ('g', 720),
        ('h', 726),
        ('j', 505),
        ('k', 685),
        ('w', 959),
        ('x', 635),
        ('z', 609),
        ('~', 667),
    ];
    for (ch, width) in cases {
        assert_eq!(
            deckcraft_fonts::measured_advance_styled("Copperplate Gothic Bold", false, false, ch),
            Some(width),
            "Copperplate Gothic Bold bold=false italic=false {ch:?}",
        );
    }
}

#[test]
fn arial_black_missing_advances() {
    let cases = [('$', 667), ('&', 889), ('\'', 278), ('@', 740)];
    for (ch, width) in cases {
        assert_eq!(
            deckcraft_fonts::measured_advance_styled("Arial Black", false, false, ch),
            Some(width),
            "Arial Black bold=false italic=false {ch:?}",
        );
    }
}

#[test]
fn arial_narrow_bold_missing_advances() {
    let cases = [('"', 389), ('\'', 195), ('*', 319), ('<', 479), ('>', 479), ('[', 273), (']', 273), ('~', 479), ('Ø', 638)];
    for (ch, width) in cases {
        assert_eq!(
            deckcraft_fonts::measured_advance_styled("Arial Narrow", true, false, ch),
            Some(width),
            "Arial Narrow bold=true italic=false {ch:?}",
        );
    }
}

#[test]
fn garamond_bold_missing_advances() {
    let cases = [('#', 667), ('$', 469), ('%', 833), ('*', 490), ('+', 667), (';', 260), ('=', 667), ('>', 667), ('K', 677)];
    for (ch, width) in cases {
        assert_eq!(deckcraft_fonts::measured_advance_styled("Garamond", true, false, ch), Some(width), "Garamond bold=true italic=false {ch:?}",);
    }
}

#[test]
fn bookman_bold_missing_advances() {
    let cases = [
        ('+', 600),
        (',', 340),
        ('-', 360),
        ('.', 340),
        ('0', 660),
        ('1', 660),
        ('2', 660),
        ('3', 660),
        ('5', 660),
        ('6', 660),
        ('8', 660),
        ('9', 660),
        (':', 340),
        ('<', 600),
        ('>', 600),
        ('?', 660),
        ('D', 780),
        ('F', 680),
        ('G', 780),
        ('I', 400),
        ('N', 740),
        ('Q', 800),
        ('W', 940),
        ('Y', 700),
        ('j', 340),
        ('k', 660),
        ('q', 620),
        ('x', 600),
        ('y', 620),
        ('z', 560),
        ('~', 600),
    ];
    for (ch, width) in cases {
        assert_eq!(
            deckcraft_fonts::measured_advance_styled("Bookman Old Style", true, false, ch),
            Some(width),
            "Bookman Old Style bold=true italic=false {ch:?}",
        );
    }
}

#[test]
fn century_gothic_bold_missing_advances() {
    let cases = [
        ('!', 280),
        ('$', 560),
        ('%', 860),
        ('&', 680),
        ('+', 600),
        ('<', 600),
        ('=', 600),
        ('>', 600),
        ('J', 480),
        ('K', 620),
        ('V', 700),
        ('X', 680),
        ('~', 600),
        ('±', 549),
        ('½', 840),
    ];
    for (ch, width) in cases {
        assert_eq!(
            deckcraft_fonts::measured_advance_styled("Century Gothic", true, false, ch),
            Some(width),
            "Century Gothic bold=true italic=false {ch:?}",
        );
    }
}

#[test]
fn cambria_regular_missing_advances() {
    let cases = [
        ('%', 890),
        ('&', 688),
        ('+', 554),
        (';', 264),
        ('<', 554),
        ('=', 554),
        ('>', 554),
        ('?', 422),
        ('D', 662),
        ('J', 307),
        ('K', 629),
        ('Q', 653),
        ('V', 604),
        ('Y', 570),
        ('Z', 538),
        ('[', 350),
        (']', 350),
        ('^', 554),
        ('_', 371),
        ('~', 712),
    ];
    for (ch, width) in cases {
        assert_eq!(deckcraft_fonts::measured_advance_styled("Cambria", false, false, ch), Some(width), "Cambria bold=false italic=false {ch:?}",);
    }
}

#[test]
fn impact_missing_advances() {
    let cases = [('\'', 185), ('X', 482), ('q', 518)];
    for (ch, width) in cases {
        assert_eq!(deckcraft_fonts::measured_advance_styled("Impact", false, false, ch), Some(width), "Impact bold=false italic=false {ch:?}",);
    }
}

#[test]
fn book_antiqua_bold_italic_missing_advances() {
    let cases = [
        ('!', 333),
        ('$', 500),
        ('%', 889),
        ('&', 833),
        ('(', 333),
        (')', 333),
        ('*', 444),
        ('+', 606),
        (',', 250),
        ('.', 250),
        ('0', 500),
        ('3', 500),
        ('4', 500),
        ('5', 500),
        ('7', 500),
        (':', 250),
        ('?', 444),
        ('C', 685),
        ('D', 778),
        ('F', 556),
        ('G', 778),
        ('H', 778),
        ('I', 389),
        ('J', 389),
        ('K', 722),
        ('M', 944),
        ('Q', 833),
        ('S', 556),
        ('T', 611),
        ('U', 778),
        ('W', 1000),
        ('Y', 611),
        ('b', 537),
        ('d', 556),
        ('h', 556),
        ('j', 333),
        ('m', 833),
        ('x', 500),
        ('z', 500),
        ('~', 606),
    ];
    for (ch, width) in cases {
        assert_eq!(
            deckcraft_fonts::measured_advance_styled("Book Antiqua", true, true, ch),
            Some(width),
            "Book Antiqua bold=true italic=true {ch:?}",
        );
    }
}

#[test]
fn georgia_bold_missing_advances() {
    let cases = [('7', 554), ('U', 833), ('W', 1126), ('Z', 689)];
    for (ch, width) in cases {
        assert_eq!(deckcraft_fonts::measured_advance_styled("Georgia", true, false, ch), Some(width), "Georgia bold=true italic=false {ch:?}",);
    }
}

#[test]
fn garamond_italic_missing_advances() {
    let cases = [('(', 271), ('H', 771), ('I', 323), ('J', 323), ('K', 594), ('N', 781), ('Q', 688), ('W', 885), ('j', 208), ('x', 500)];
    for (ch, width) in cases {
        assert_eq!(deckcraft_fonts::measured_advance_styled("Garamond", false, true, ch), Some(width), "Garamond bold=false italic=true {ch:?}",);
    }
}

#[test]
fn bookman_regular_missing_advances() {
    let cases = [
        (' ', 320),
        ('$', 620),
        ('\'', 220),
        ('(', 300),
        (')', 300),
        (',', 320),
        ('-', 400),
        ('.', 320),
        ('/', 600),
        ('0', 620),
        ('1', 620),
        ('2', 620),
        ('3', 620),
        ('4', 620),
        ('5', 620),
        ('6', 620),
        ('7', 620),
        ('8', 620),
        ('9', 620),
        (':', 320),
        ('<', 600),
        ('>', 600),
        ('?', 540),
        ('A', 680),
        ('B', 740),
        ('C', 740),
        ('D', 800),
        ('E', 720),
        ('F', 640),
        ('G', 800),
        ('H', 800),
        ('I', 340),
        ('J', 600),
        ('K', 720),
        ('L', 600),
        ('M', 920),
        ('N', 740),
        ('P', 620),
        ('R', 720),
        ('S', 660),
        ('T', 620),
        ('U', 780),
        ('V', 700),
        ('W', 960),
        ('Y', 640),
        ('Z', 640),
        ('_', 500),
        ('a', 580),
        ('b', 620),
        ('c', 520),
        ('d', 620),
        ('g', 540),
        ('h', 660),
        ('j', 300),
        ('k', 620),
        ('l', 300),
        ('m', 940),
        ('n', 660),
        ('o', 560),
        ('p', 620),
        ('s', 520),
        ('t', 380),
        ('u', 680),
        ('v', 520),
        ('w', 780),
        ('x', 560),
        ('y', 540),
        ('|', 600),
    ];
    for (ch, width) in cases {
        assert_eq!(
            deckcraft_fonts::measured_advance_styled("Bookman Old Style", false, false, ch),
            Some(width),
            "Bookman Old Style bold=false italic=false {ch:?}",
        );
    }
}

#[test]
fn georgia_italic_missing_advances() {
    let cases = [
        (':', 384),
        ('B', 654),
        ('E', 653),
        ('H', 815),
        ('L', 604),
        ('M', 927),
        ('N', 767),
        ('O', 730),
        ('P', 610),
        ('Q', 730),
        ('R', 702),
        ('S', 561),
        ('b', 554),
        ('v', 538),
        ('y', 560),
    ];
    for (ch, width) in cases {
        assert_eq!(deckcraft_fonts::measured_advance_styled("Georgia", false, true, ch), Some(width), "Georgia bold=false italic=true {ch:?}",);
    }
}

#[test]
fn trebuchet_bold_missing_advances() {
    let cases = [('&', 706), ('/', 390), ('X', 601), ('Ø', 684)];
    for (ch, width) in cases {
        assert_eq!(
            deckcraft_fonts::measured_advance_styled("Trebuchet MS", true, false, ch),
            Some(width),
            "Trebuchet MS bold=true italic=false {ch:?}",
        );
    }
}

#[test]
fn lucida_console_missing_advances() {
    let cases = [
        ('!', 603),
        ('"', 603),
        ('+', 603),
        (';', 603),
        ('<', 603),
        ('=', 603),
        ('[', 603),
        (']', 603),
        ('_', 603),
        ('a', 603),
        ('b', 603),
        ('c', 603),
        ('d', 603),
        ('f', 603),
        ('g', 603),
        ('h', 603),
        ('i', 603),
        ('j', 603),
        ('k', 603),
        ('l', 603),
        ('m', 603),
        ('s', 603),
        ('v', 603),
        ('w', 603),
        ('y', 603),
        ('z', 603),
        ('{', 603),
        ('}', 603),
    ];
    for (ch, width) in cases {
        assert_eq!(
            deckcraft_fonts::measured_advance_styled("Lucida Console", false, false, ch),
            Some(width),
            "Lucida Console bold=false italic=false {ch:?}",
        );
    }
}

#[test]
fn franklin_gothic_medium_missing_advances() {
    let cases = [
        ('(', 293),
        (')', 293),
        (',', 241),
        ('-', 241),
        ('.', 241),
        ('/', 479),
        ('0', 586),
        ('1', 586),
        ('2', 586),
        ('3', 586),
        ('4', 586),
        ('5', 586),
        ('6', 586),
        ('7', 586),
        ('8', 586),
        ('9', 586),
        (':', 241),
        ('B', 607),
        ('F', 508),
        ('G', 642),
        ('J', 372),
        ('L', 499),
        ('P', 599),
        ('Q', 644),
        ('U', 595),
        ('V', 541),
        ('W', 883),
        ('X', 566),
        ('b', 539),
        ('c', 466),
        ('d', 539),
        ('f', 316),
        ('g', 518),
        ('h', 542),
        ('i', 245),
        ('j', 245),
        ('k', 532),
        ('l', 245),
        ('m', 870),
        ('n', 542),
        ('o', 529),
        ('p', 539),
        ('q', 542),
        ('u', 540),
        ('v', 444),
        ('w', 697),
        ('x', 441),
        ('y', 442),
        ('z', 418),
    ];
    for (ch, width) in cases {
        assert_eq!(
            deckcraft_fonts::measured_advance_styled("Franklin Gothic Medium", false, false, ch),
            Some(width),
            "Franklin Gothic Medium bold=false italic=false {ch:?}",
        );
    }
}

#[test]
fn cambria_bold_missing_advances() {
    let cases = [
        ('0', 573),
        ('1', 592),
        ('2', 592),
        ('3', 592),
        ('4', 592),
        ('5', 592),
        ('6', 592),
        ('7', 573),
        ('9', 592),
        ('M', 818),
        ('O', 675),
        ('V', 596),
        ('W', 930),
    ];
    for (ch, width) in cases {
        assert_eq!(deckcraft_fonts::measured_advance_styled("Cambria", true, false, ch), Some(width), "Cambria bold=true italic=false {ch:?}",);
    }
}

#[test]
fn century_gothic_regular_missing_advances() {
    let cases = [('&', 757), ('+', 606), ('=', 606), ('K', 591), ('Z', 480)];
    for (ch, width) in cases {
        assert_eq!(
            deckcraft_fonts::measured_advance_styled("Century Gothic", false, false, ch),
            Some(width),
            "Century Gothic bold=false italic=false {ch:?}",
        );
    }
}

#[test]
fn lucida_sans_unicode_missing_advances() {
    let cases = [('%', 668), ('*', 482), (';', 316), ('Q', 777), ('Z', 604), ('^', 632), ('_', 500), ('~', 632)];
    for (ch, width) in cases {
        assert_eq!(
            deckcraft_fonts::measured_advance_styled("Lucida Sans Unicode", false, false, ch),
            Some(width),
            "Lucida Sans Unicode bold=false italic=false {ch:?}",
        );
    }
}

#[test]
fn garamond_regular_missing_advances() {
    let cases = [('Z', 656), ('[', 271), (']', 271), ('÷', 549)];
    for (ch, width) in cases {
        assert_eq!(deckcraft_fonts::measured_advance_styled("Garamond", false, false, ch), Some(width), "Garamond bold=false italic=false {ch:?}",);
    }
}

#[test]
fn book_antiqua_italic_missing_advances() {
    let cases = [('0', 500), ('5', 500), ('?', 500), ('W', 944), ('j', 278), ('w', 722), ('z', 444)];
    for (ch, width) in cases {
        assert_eq!(
            deckcraft_fonts::measured_advance_styled("Book Antiqua", false, true, ch),
            Some(width),
            "Book Antiqua bold=false italic=true {ch:?}",
        );
    }
}

#[test]
fn microsoft_sans_serif_missing_advances() {
    let cases = [('$', 556), ('T', 611)];
    for (ch, width) in cases {
        assert_eq!(
            deckcraft_fonts::measured_advance_styled("Microsoft Sans Serif", false, false, ch),
            Some(width),
            "Microsoft Sans Serif bold=false italic=false {ch:?}",
        );
    }
}

#[test]
fn trebuchet_italic_missing_advances() {
    let cases = [('/', 524), ('N', 638), ('O', 674), ('T', 581), ('U', 648), ('k', 504)];
    for (ch, width) in cases {
        assert_eq!(
            deckcraft_fonts::measured_advance_styled("Trebuchet MS", false, true, ch),
            Some(width),
            "Trebuchet MS bold=false italic=true {ch:?}",
        );
    }
}

#[test]
fn bookman_bold_italic_missing_advances() {
    let cases = [
        ('"', 380),
        ('(', 260),
        (')', 260),
        (',', 340),
        ('0', 680),
        ('3', 680),
        ('4', 680),
        ('8', 680),
        ('9', 680),
        ('>', 620),
        ('B', 720),
        ('C', 700),
        ('F', 660),
        ('N', 740),
        ('P', 640),
        ('Q', 760),
        ('R', 740),
        ('p', 660),
        ('t', 440),
    ];
    for (ch, width) in cases {
        assert_eq!(
            deckcraft_fonts::measured_advance_styled("Bookman Old Style", true, true, ch),
            Some(width),
            "Bookman Old Style bold=true italic=true {ch:?}",
        );
    }
}

#[test]
fn century_gothic_bold_italic_missing_advances() {
    let cases = [('0', 560), ('1', 560), ('4', 560), ('5', 560), ('9', 560), ('F', 480), ('J', 480), ('L', 440)];
    for (ch, width) in cases {
        assert_eq!(
            deckcraft_fonts::measured_advance_styled("Century Gothic", true, true, ch),
            Some(width),
            "Century Gothic bold=true italic=true {ch:?}",
        );
    }
}

#[test]
fn palatino_regular_missing_advances() {
    let cases = [('"', 371), ('*', 389), ('>', 500), ('|', 500)];
    for (ch, width) in cases {
        assert_eq!(
            deckcraft_fonts::measured_advance_styled("Palatino Linotype", false, false, ch),
            Some(width),
            "Palatino Linotype bold=false italic=false {ch:?}",
        );
    }
}

#[test]
fn century_gothic_italic_missing_advances() {
    let cases = [
        ('!', 295),
        ('&', 757),
        ('*', 425),
        ('5', 554),
        ('7', 554),
        ('8', 554),
        ('9', 554),
        ('J', 482),
        ('K', 591),
        ('N', 740),
        ('O', 869),
        ('X', 609),
        ('j', 203),
        ('z', 425),
    ];
    for (ch, width) in cases {
        assert_eq!(
            deckcraft_fonts::measured_advance_styled("Century Gothic", false, true, ch),
            Some(width),
            "Century Gothic bold=false italic=true {ch:?}",
        );
    }
}

#[test]
fn georgia_bold_italic_missing_advances() {
    let cases = [('*', 482), ('?', 548), ('B', 759), ('G', 807), ('M', 1033), ('O', 820), ('W', 1126), ('k', 641)];
    for (ch, width) in cases {
        assert_eq!(deckcraft_fonts::measured_advance_styled("Georgia", true, true, ch), Some(width), "Georgia bold=true italic=true {ch:?}",);
    }
}

#[test]
fn footlight_mt_light_missing_advances() {
    let cases = [('5', 552), ('6', 552), ('7', 552), ('9', 552), ('J', 292), ('_', 500)];
    for (ch, width) in cases {
        assert_eq!(
            deckcraft_fonts::measured_advance_styled("Footlight MT Light", false, false, ch),
            Some(width),
            "Footlight MT Light bold=false italic=false {ch:?}",
        );
    }
}

#[test]
fn bookman_italic_missing_advances() {
    let cases = [('c', 480), ('g', 560), ('i', 280), ('p', 600), ('s', 540), ('t', 340)];
    for (ch, width) in cases {
        assert_eq!(
            deckcraft_fonts::measured_advance_styled("Bookman Old Style", false, true, ch),
            Some(width),
            "Bookman Old Style bold=false italic=true {ch:?}",
        );
    }
}

#[test]
fn trebuchet_regular_missing_advances() {
    let cases = [('K', 576)];
    for (ch, width) in cases {
        assert_eq!(
            deckcraft_fonts::measured_advance_styled("Trebuchet MS", false, false, ch),
            Some(width),
            "Trebuchet MS bold=false italic=false {ch:?}",
        );
    }
}

#[test]
fn century_schoolbook_regular_missing_advances() {
    let cases = [
        (',', 278),
        ('A', 722),
        ('C', 722),
        ('D', 778),
        ('H', 833),
        ('J', 556),
        ('O', 778),
        ('P', 667),
        ('R', 722),
        ('S', 630),
        ('T', 667),
        ('a', 556),
        ('c', 444),
        ('d', 574),
        ('e', 500),
        ('f', 333),
        ('g', 537),
        ('h', 611),
        ('i', 315),
        ('l', 315),
        ('m', 889),
        ('n', 611),
        ('o', 500),
        ('p', 574),
        ('r', 444),
        ('s', 463),
        ('t', 389),
        ('u', 611),
        ('y', 537),
        ('z', 481),
    ];
    for (ch, width) in cases {
        assert_eq!(
            deckcraft_fonts::measured_advance_styled("Century Schoolbook", false, false, ch),
            Some(width),
            "Century Schoolbook bold=false italic=false {ch:?}",
        );
    }
}

#[test]
fn monotype_corsiva_missing_advances() {
    let cases = [('V', 640)];
    for (ch, width) in cases {
        assert_eq!(
            deckcraft_fonts::measured_advance_styled("Monotype Corsiva", false, false, ch),
            Some(width),
            "Monotype Corsiva bold=false italic=false {ch:?}",
        );
    }
}

#[test]
fn georgia_regular_missing_advances() {
    let cases = [('*', 472)];
    for (ch, width) in cases {
        assert_eq!(deckcraft_fonts::measured_advance_styled("Georgia", false, false, ch), Some(width), "Georgia bold=false italic=false {ch:?}",);
    }
}

#[test]
fn lucida_handwriting_missing_advances() {
    let cases = [('F', 613)];
    for (ch, width) in cases {
        assert_eq!(
            deckcraft_fonts::measured_advance_styled("Lucida Handwriting", false, false, ch),
            Some(width),
            "Lucida Handwriting bold=false italic=false {ch:?}",
        );
    }
}

#[test]
fn book_antiqua_regular_missing_advances() {
    let cases = [('"', 371), ('\'', 208), ('@', 747), ('Ø', 833)];
    for (ch, width) in cases {
        assert_eq!(
            deckcraft_fonts::measured_advance_styled("Book Antiqua", false, false, ch),
            Some(width),
            "Book Antiqua bold=false italic=false {ch:?}",
        );
    }
}

#[test]
fn century_schoolbook_bold_missing_advances() {
    let cases = [('G', 815)];
    for (ch, width) in cases {
        assert_eq!(
            deckcraft_fonts::measured_advance_styled("Century Schoolbook", true, false, ch),
            Some(width),
            "Century Schoolbook bold=true italic=false {ch:?}",
        );
    }
}

#[test]
fn rockwell_missing_advances() {
    let cases = [
        (' ', 250),
        ('&', 677),
        ('(', 375),
        (')', 375),
        (',', 292),
        ('-', 354),
        ('.', 292),
        ('/', 438),
        ('0', 542),
        ('1', 542),
        ('2', 542),
        ('3', 542),
        ('4', 542),
        ('5', 542),
        ('7', 542),
        ('9', 542),
        ('?', 469),
        ('A', 698),
        ('B', 583),
        ('C', 760),
        ('E', 625),
        ('F', 552),
        ('G', 802),
        ('I', 313),
        ('K', 625),
        ('L', 521),
        ('M', 875),
        ('N', 719),
        ('O', 802),
        ('P', 573),
        ('Q', 802),
        ('R', 604),
        ('S', 531),
        ('T', 573),
        ('U', 677),
        ('V', 708),
        ('W', 1000),
        ('Z', 563),
        ('a', 531),
        ('b', 646),
        ('c', 521),
        ('d', 625),
        ('e', 573),
        ('f', 292),
        ('g', 625),
        ('j', 292),
        ('l', 292),
        ('m', 865),
        ('n', 573),
        ('p', 625),
        ('r', 417),
        ('t', 302),
        ('u', 563),
        ('v', 542),
        ('w', 771),
        ('x', 552),
        ('y', 563),
    ];
    for (ch, width) in cases {
        assert_eq!(deckcraft_fonts::measured_advance_styled("Rockwell", false, false, ch), Some(width), "Rockwell bold=false italic=false {ch:?}",);
    }
}

#[test]
fn segoe_ui_regular_missing_advances() {
    let cases = [('+', 684), ('=', 684)];
    for (ch, width) in cases {
        assert_eq!(deckcraft_fonts::measured_advance_styled("Segoe UI", false, false, ch), Some(width), "Segoe UI bold=false italic=false {ch:?}",);
    }
}

#[test]
fn gill_sans_mt_regular_missing_advances() {
    let cases = [('M', 781)];
    for (ch, width) in cases {
        assert_eq!(
            deckcraft_fonts::measured_advance_styled("Gill Sans MT", false, false, ch),
            Some(width),
            "Gill Sans MT bold=false italic=false {ch:?}",
        );
    }
}

#[test]
fn lucida_sans_demi_missing_advances() {
    let cases = [('?', 497), ('H', 780), ('W', 904), ('j', 333)];
    for (ch, width) in cases {
        assert_eq!(
            deckcraft_fonts::measured_advance_styled("Lucida Sans", true, false, ch),
            Some(width),
            "Lucida Sans bold=true italic=false {ch:?}",
        );
    }
}

#[test]
fn lucida_sans_regular_missing_advances() {
    let cases = [('$', 632), ('%', 668), ('/', 494), ('6', 632), ('9', 632), ('>', 632), ('Q', 777), ('U', 693), ('W', 855), ('½', 801)];
    for (ch, width) in cases {
        assert_eq!(
            deckcraft_fonts::measured_advance_styled("Lucida Sans", false, false, ch),
            Some(width),
            "Lucida Sans bold=false italic=false {ch:?}",
        );
    }
}

#[test]
fn lucida_sans_demi_italic_missing_advances() {
    let cases = [('N', 762)];
    for (ch, width) in cases {
        assert_eq!(deckcraft_fonts::measured_advance_styled("Lucida Sans", true, true, ch), Some(width), "Lucida Sans bold=true italic=true {ch:?}",);
    }
}

#[test]
fn verdana_regular_missing_advances() {
    let cases = [('§', 636)];
    for (ch, width) in cases {
        assert_eq!(deckcraft_fonts::measured_advance_styled("Verdana", false, false, ch), Some(width), "Verdana bold=false italic=false {ch:?}",);
    }
}
