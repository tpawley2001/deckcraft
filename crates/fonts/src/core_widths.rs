//! Measured advance widths for families PowerPoint always has (they ship with Windows) but that
//! DeckCraft cannot bundle. Text in such a family is drawn with its substitute face's outlines
//! (see [`crate::FontDb::document_face`]) but advances by the widths PowerPoint uses, so lines
//! break, centre and wrap where PowerPoint puts them.
//! Garamond regular/bold kern pairs are measured from PowerPoint's PDF export.
//! Tahoma, Verdana, Century Gothic and Trebuchet MS also use measured PowerPoint PDF pair kerning.
//!
//! Widths are in 1/1000 em, read from the font `Widths` arrays of PDFs PowerPoint exported
//! (observed behaviour; no font data is copied). Characters PowerPoint writes through a CID-keyed
//! font of the same face (curly quotes, dashes, bullets, ellipsis, Greek and Cyrillic letters,
//! maths signs) come from that font's `/W` array, mapped through its `ToUnicode` CMap.
//! Families with italic tables (Garamond, Georgia,
//! Book Antiqua, Century Gothic, Trebuchet MS, Aptos, Palatino Linotype, Bookman Old Style, Segoe UI,
//! Lucida Sans, Gill Sans MT, Tw Cen MT) advance italic text by them; a style without its own table (every italic of the
//! other families) has the upright widths, as in those PDFs. Families covered: Comic Sans MS,
//! Verdana, Arial Black, Tahoma (no italic), Arial Narrow, Garamond, Georgia, Book Antiqua, Century
//! Gothic, Trebuchet MS, Aptos, Aptos Display, Arial Rounded MT Bold, Palatino Linotype, Bookman Old
//! Style, Monotype Corsiva, Microsoft Sans Serif, Segoe UI, Lucida Sans, Lucida Sans Unicode, Impact,
//! Franklin Gothic Medium, Calibri Light, Cambria, Consolas, Gill Sans MT, Lucida Console, Tw Cen MT,
//! Berlin Sans FB, Tempus Sans ITC, Footlight MT Light, Lucida Handwriting, Felix Titling,
//! Century Schoolbook, Lucida Sans Typewriter, Elephant, Franklin Gothic Book, Copperplate Gothic
//! Bold, Broadway, Mistral, Stencil, Haettenschweiler, Century, Batang, Lucida Fax, Rockwell,
//! Agency FB, Brush Script MT, Script MT Bold and Calisto MT.

use crate::FontFace;

/// One family's measured widths: sorted `(char, advance)` pairs per style. Italic styles without
/// their own table share the upright widths (italic -> regular, bold italic -> bold).
struct Family {
    name: &'static str,
    regular: &'static [(char, u16)],
    bold: &'static [(char, u16)],
    italic: Option<&'static [(char, u16)]>,
    bold_italic: Option<&'static [(char, u16)]>,
    /// Measured pair kerning, sorted `((left, right), kern)` in 1/1000 em (positive is looser),
    /// applied to kerned runs; empty until measured for the family.
    kern: &'static [((char, char), i16)],
    /// Bold pair kerning, in the same units and order as regular kerning.
    kern_bold: &'static [((char, char), i16)],
}

const FAMILIES: &[Family] = &[
    Family { name: "Batang", regular: BATANG_REGULAR, bold: BATANG_REGULAR, italic: None, bold_italic: None, kern: &[], kern_bold: &[] },
    Family { name: "Comic Sans MS", regular: COMIC_SANS_REGULAR, bold: COMIC_SANS_BOLD, italic: None, bold_italic: None, kern: &[], kern_bold: &[] },
    Family { name: "Verdana", regular: VERDANA_REGULAR, bold: VERDANA_BOLD, italic: None, bold_italic: None, kern: VERDANA_KERN, kern_bold: &[] },
    Family {
        name: "Arial Black",
        regular: ARIAL_BLACK,
        bold: ARIAL_BLACK,
        italic: None,
        bold_italic: None,
        kern: ARIAL_BLACK_KERN,
        kern_bold: ARIAL_BLACK_KERN,
    },
    Family { name: "Tahoma", regular: TAHOMA_REGULAR, bold: TAHOMA_BOLD, italic: None, bold_italic: None, kern: TAHOMA_KERN, kern_bold: &[] },
    Family {
        name: "Arial Narrow",
        regular: ARIAL_NARROW_REGULAR,
        bold: ARIAL_NARROW_BOLD,
        italic: None,
        bold_italic: None,
        kern: &[],
        kern_bold: &[],
    },
    Family {
        name: "Garamond",
        regular: GARAMOND_REGULAR,
        bold: GARAMOND_BOLD,
        italic: Some(GARAMOND_ITALIC),
        bold_italic: None,
        kern: GARAMOND_KERN,
        kern_bold: GARAMOND_BOLD_KERN,
    },
    Family {
        name: "Georgia",
        regular: GEORGIA_REGULAR,
        bold: GEORGIA_BOLD,
        italic: Some(GEORGIA_ITALIC),
        bold_italic: Some(GEORGIA_BOLD_ITALIC),
        kern: &[],
        kern_bold: &[],
    },
    Family {
        name: "Book Antiqua",
        regular: BOOK_ANTIQUA_REGULAR,
        bold: BOOK_ANTIQUA_BOLD,
        italic: Some(BOOK_ANTIQUA_ITALIC),
        bold_italic: Some(BOOK_ANTIQUA_BOLD_ITALIC),
        kern: &[],
        kern_bold: &[],
    },
    Family {
        name: "Century Gothic",
        regular: CENTURY_GOTHIC_REGULAR,
        bold: CENTURY_GOTHIC_BOLD,
        italic: Some(CENTURY_GOTHIC_ITALIC),
        bold_italic: Some(CENTURY_GOTHIC_BOLD_ITALIC),
        kern: CENTURY_GOTHIC_KERN,
        kern_bold: &[],
    },
    Family {
        name: "Trebuchet MS",
        regular: TREBUCHET_REGULAR,
        bold: TREBUCHET_BOLD,
        italic: Some(TREBUCHET_ITALIC),
        bold_italic: None,
        kern: TREBUCHET_KERN,
        kern_bold: TREBUCHET_BOLD_KERN,
    },
    Family { name: "Aptos", regular: APTOS_REGULAR, bold: APTOS_BOLD, italic: Some(APTOS_ITALIC), bold_italic: None, kern: &[], kern_bold: &[] },
    Family { name: "Aptos Display", regular: APTOS_DISPLAY, bold: APTOS_DISPLAY, italic: None, bold_italic: None, kern: &[], kern_bold: &[] },
    Family {
        name: "Arial Rounded MT Bold",
        regular: ARIAL_ROUNDED_BOLD,
        bold: ARIAL_ROUNDED_BOLD,
        italic: None,
        bold_italic: None,
        kern: &[],
        kern_bold: &[],
    },
    Family {
        name: "Palatino Linotype",
        regular: PALATINO_REGULAR,
        bold: PALATINO_BOLD,
        italic: Some(PALATINO_ITALIC),
        bold_italic: Some(PALATINO_BOLD_ITALIC),
        kern: &[],
        kern_bold: &[],
    },
    Family {
        name: "Bookman Old Style",
        regular: BOOKMAN_REGULAR,
        bold: BOOKMAN_BOLD,
        italic: Some(BOOKMAN_ITALIC),
        bold_italic: Some(BOOKMAN_BOLD_ITALIC),
        kern: &[],
        kern_bold: &[],
    },
    Family {
        name: "Monotype Corsiva",
        regular: MONOTYPE_CORSIVA,
        bold: MONOTYPE_CORSIVA,
        italic: None,
        bold_italic: None,
        kern: &[],
        kern_bold: &[],
    },
    Family {
        name: "Microsoft Sans Serif",
        regular: MICROSOFT_SANS_SERIF,
        bold: MICROSOFT_SANS_SERIF,
        italic: None,
        bold_italic: None,
        kern: &[],
        kern_bold: &[],
    },
    Family {
        name: "Segoe UI",
        regular: SEGOE_UI_REGULAR,
        bold: SEGOE_UI_BOLD,
        italic: Some(SEGOE_UI_ITALIC),
        bold_italic: Some(SEGOE_UI_BOLD_ITALIC),
        kern: &[],
        kern_bold: &[],
    },
    Family {
        name: "Lucida Sans",
        regular: LUCIDA_SANS_REGULAR,
        bold: LUCIDA_SANS_DEMI,
        italic: Some(LUCIDA_SANS_ITALIC),
        bold_italic: Some(LUCIDA_SANS_DEMI_ITALIC),
        kern: &[],
        kern_bold: &[],
    },
    Family {
        name: "Lucida Sans Unicode",
        regular: LUCIDA_SANS_UNICODE,
        bold: LUCIDA_SANS_UNICODE,
        italic: None,
        bold_italic: None,
        kern: &[],
        kern_bold: &[],
    },
    Family { name: "Impact", regular: IMPACT, bold: IMPACT, italic: None, bold_italic: None, kern: &[], kern_bold: &[] },
    Family {
        name: "Franklin Gothic Medium",
        regular: FRANKLIN_GOTHIC_MEDIUM,
        bold: FRANKLIN_GOTHIC_MEDIUM,
        italic: None,
        bold_italic: None,
        kern: &[],
        kern_bold: &[],
    },
    Family { name: "Calibri Light", regular: CALIBRI_LIGHT, bold: CALIBRI_LIGHT, italic: None, bold_italic: None, kern: &[], kern_bold: &[] },
    Family { name: "Cambria", regular: CAMBRIA_REGULAR, bold: CAMBRIA_BOLD, italic: None, bold_italic: None, kern: &[], kern_bold: &[] },
    Family { name: "Calisto MT", regular: CALISTO_REGULAR, bold: CALISTO_BOLD, italic: None, bold_italic: None, kern: &[], kern_bold: &[] },
    Family { name: "Consolas", regular: CONSOLAS, bold: CONSOLAS, italic: None, bold_italic: None, kern: &[], kern_bold: &[] },
    Family {
        name: "Gill Sans MT",
        regular: GILL_SANS_MT_REGULAR,
        bold: GILL_SANS_MT_REGULAR,
        italic: Some(GILL_SANS_MT_ITALIC),
        bold_italic: None,
        kern: &[],
        kern_bold: &[],
    },
    Family { name: "Lucida Console", regular: LUCIDA_CONSOLE, bold: LUCIDA_CONSOLE, italic: None, bold_italic: None, kern: &[], kern_bold: &[] },
    Family {
        name: "Tw Cen MT",
        regular: TW_CEN_MT_REGULAR,
        bold: TW_CEN_MT_BOLD,
        italic: Some(TW_CEN_MT_ITALIC),
        bold_italic: None,
        kern: &[],
        kern_bold: &[],
    },
    Family {
        name: "Berlin Sans FB",
        regular: BERLIN_SANS_FB_REGULAR,
        bold: BERLIN_SANS_FB_BOLD,
        italic: None,
        bold_italic: None,
        kern: &[],
        kern_bold: &[],
    },
    Family { name: "Tempus Sans ITC", regular: TEMPUS_SANS_ITC, bold: TEMPUS_SANS_ITC, italic: None, bold_italic: None, kern: &[], kern_bold: &[] },
    Family {
        name: "Footlight MT Light",
        regular: FOOTLIGHT_MT_LIGHT,
        bold: FOOTLIGHT_MT_LIGHT,
        italic: None,
        bold_italic: None,
        kern: &[],
        kern_bold: &[],
    },
    Family {
        name: "Lucida Handwriting",
        regular: LUCIDA_HANDWRITING,
        bold: LUCIDA_HANDWRITING,
        italic: None,
        bold_italic: None,
        kern: &[],
        kern_bold: &[],
    },
    Family { name: "Felix Titling", regular: FELIX_TITLING, bold: FELIX_TITLING, italic: None, bold_italic: None, kern: &[], kern_bold: &[] },
    Family {
        name: "Century Schoolbook",
        regular: CENTURY_SCHOOLBOOK_REGULAR,
        bold: CENTURY_SCHOOLBOOK_BOLD,
        italic: None,
        bold_italic: None,
        kern: &[],
        kern_bold: &[],
    },
    Family {
        name: "Lucida Sans Typewriter",
        regular: LUCIDA_SANS_TYPEWRITER,
        bold: LUCIDA_SANS_TYPEWRITER,
        italic: None,
        bold_italic: None,
        kern: &[],
        kern_bold: &[],
    },
    Family { name: "Elephant", regular: ELEPHANT, bold: ELEPHANT, italic: None, bold_italic: None, kern: &[], kern_bold: &[] },
    Family {
        name: "Franklin Gothic Book",
        regular: FRANKLIN_GOTHIC_BOOK,
        bold: FRANKLIN_GOTHIC_BOOK,
        italic: None,
        bold_italic: None,
        kern: &[],
        kern_bold: &[],
    },
    Family {
        name: "Copperplate Gothic Bold",
        regular: COPPERPLATE_GOTHIC_BOLD,
        bold: COPPERPLATE_GOTHIC_BOLD,
        italic: None,
        bold_italic: None,
        kern: &[],
        kern_bold: &[],
    },
    Family { name: "Broadway", regular: BROADWAY, bold: BROADWAY, italic: None, bold_italic: None, kern: &[], kern_bold: &[] },
    Family { name: "Mistral", regular: MISTRAL, bold: MISTRAL, italic: None, bold_italic: None, kern: &[], kern_bold: &[] },
    Family { name: "Stencil", regular: STENCIL, bold: STENCIL, italic: None, bold_italic: None, kern: &[], kern_bold: &[] },
    Family {
        name: "Haettenschweiler",
        regular: HAETTENSCHWEILER,
        bold: HAETTENSCHWEILER,
        italic: None,
        bold_italic: None,
        kern: &[],
        kern_bold: &[],
    },
    Family { name: "Century", regular: CENTURY, bold: CENTURY, italic: None, bold_italic: None, kern: &[], kern_bold: &[] },
    Family { name: "Lucida Fax", regular: LUCIDA_FAX_REGULAR, bold: LUCIDA_FAX_DEMI, italic: None, bold_italic: None, kern: &[], kern_bold: &[] },
    Family { name: "Rockwell", regular: ROCKWELL, bold: ROCKWELL_BOLD, italic: None, bold_italic: None, kern: &[], kern_bold: &[] },
    Family { name: "Agency FB", regular: AGENCY_FB_REGULAR, bold: AGENCY_FB_BOLD, italic: None, bold_italic: None, kern: &[], kern_bold: &[] },
    Family { name: "Brush Script MT", regular: BRUSH_SCRIPT_MT, bold: BRUSH_SCRIPT_MT, italic: None, bold_italic: None, kern: &[], kern_bold: &[] },
    Family { name: "Script MT Bold", regular: SCRIPT_MT_BOLD, bold: SCRIPT_MT_BOLD, italic: None, bold_italic: None, kern: &[], kern_bold: &[] },
];

/// Batang, from PowerPoint's PDF export. Bold shares the observed regular advances.
#[rustfmt::skip]
const BATANG_REGULAR: &[(char, u16)] = &[
    (' ', 333),
    ('$', 561),
    ('&', 833),
    ('(', 377),
    (')', 377),
    ('+', 833),
    (',', 292),
    ('-', 625),
    ('.', 292),
    ('/', 375),
    ('0', 596),
    ('1', 596),
    ('2', 596),
    ('3', 596),
    ('4', 596),
    ('5', 596),
    ('6', 596),
    ('7', 596),
    ('8', 596),
    ('9', 596),
    (':', 333),
    ('>', 625),
    ('A', 736),
    ('B', 708),
    ('C', 708),
    ('D', 734),
    ('E', 672),
    ('F', 645),
    ('G', 740),
    ('H', 766),
    ('I', 326),
    ('J', 426),
    ('K', 746),
    ('L', 639),
    ('M', 895),
    ('N', 775),
    ('O', 736),
    ('P', 654),
    ('R', 672),
    ('S', 625),
    ('T', 750),
    ('U', 775),
    ('V', 750),
    ('W', 945),
    ('Y', 686),
    ('Z', 625),
    ('a', 542),
    ('b', 576),
    ('c', 542),
    ('d', 576),
    ('e', 576),
    ('f', 365),
    ('g', 583),
    ('h', 574),
    ('i', 289),
    ('j', 292),
    ('k', 572),
    ('l', 292),
    ('m', 846),
    ('n', 570),
    ('o', 583),
    ('p', 574),
    ('q', 574),
    ('r', 439),
    ('s', 520),
    ('t', 359),
    ('u', 566),
    ('v', 572),
    ('w', 809),
    ('x', 605),
    ('y', 588),
    ('z', 500),
    ('\u{2013}', 500),
    ('\u{2019}', 292),
    ('\u{2022}', 375),
];

/// Comic Sans MS (also italic), from PowerPoint's PDF export.
#[rustfmt::skip]
const COMIC_SANS_REGULAR: &[(char, u16)] = &[
    (' ', 299), ('!', 238), ('"', 424), ('#', 843), ('$', 693), ('%', 820), ('&', 654), ('\'', 388), ('(', 366), (')', 366),
    ('*', 530), ('+', 480), (',', 277), ('-', 417), ('.', 249), ('/', 512), ('0', 610), ('1', 450), ('2', 610), ('3', 610),
    ('4', 610), ('5', 610), ('6', 610), ('7', 610), ('8', 610), ('9', 610), (':', 299), (';', 299), ('<', 381), ('=', 510),
    ('>', 381), ('?', 524), ('@', 931), ('A', 731), ('B', 630), ('C', 603), ('D', 722), ('E', 625), ('F', 607), ('G', 680),
    ('H', 768), ('I', 546), ('J', 665), ('K', 611), ('L', 551), ('M', 883), ('N', 797), ('O', 798), ('P', 521), ('Q', 876),
    ('R', 628), ('S', 693), ('T', 680), ('U', 737), ('V', 650), ('W', 1040), ('X', 724), ('Y', 635), ('Z', 693), ('[', 376),
    ('\\', 550), (']', 376), ('^', 581), ('_', 627), ('a', 512), ('b', 593), ('c', 514), ('d', 587), ('e', 548), ('f', 508),
    ('g', 531), ('h', 578), ('i', 280), ('j', 403), ('k', 540), ('l', 274), ('m', 777), ('n', 523), ('o', 526), ('p', 535),
    ('q', 520), ('r', 480), ('s', 487), ('t', 471), ('u', 520), ('v', 486), ('w', 684), ('x', 590), ('y', 521), ('z', 538),
    ('|', 421), ('~', 598), ('©', 795), ('±', 480), ('µ', 520), ('·', 249), ('É', 625), ('×', 480), ('Ø', 798), ('è', 548),
    ('é', 548), ('ë', 548), ('ï', 280), ('÷', 480), ('ü', 520), ('\u{03A3}', 747), ('\u{03A8}', 674), ('\u{03B1}', 533), ('\u{03B5}', 492), ('\u{03BA}', 540),
    ('\u{03BC}', 520), ('\u{03C1}', 526), ('\u{03C3}', 526), ('\u{03C4}', 471), ('\u{03C6}', 615), ('\u{03C7}', 590), ('\u{03C8}', 585), ('\u{0413}', 616), ('\u{2013}', 441), ('\u{2014}', 883),
    ('\u{2015}', 883), ('\u{2018}', 180), ('\u{2019}', 180), ('\u{201C}', 394), ('\u{201D}', 394), ('\u{2022}', 387), ('\u{2026}', 675), ('\u{2248}', 620), ('\u{2265}', 381),
];

/// Comic Sans MS Bold (also bold italic), from PowerPoint's PDF export.
#[rustfmt::skip]
const COMIC_SANS_BOLD: &[(char, u16)] = &[
    (' ', 434), ('!', 238), ('#', 843), ('$', 693), ('%', 820), ('&', 654), ('\'', 434), ('(', 366), (')', 366), ('*', 530),
    ('+', 610), (',', 434), ('-', 610), ('.', 434), ('/', 512), ('0', 610), ('1', 610), ('2', 610), ('3', 610), ('4', 610),
    ('5', 610), ('6', 610), ('7', 610), ('8', 610), ('9', 610), (':', 434), (';', 434), ('<', 610), ('=', 610), ('>', 610),
    ('?', 566), ('@', 931), ('A', 731), ('B', 630), ('C', 619), ('D', 722), ('E', 625), ('F', 607), ('G', 680), ('H', 768),
    ('I', 546), ('J', 665), ('K', 611), ('L', 551), ('M', 883), ('N', 813), ('O', 798), ('P', 533), ('Q', 876), ('R', 640),
    ('S', 693), ('T', 696), ('U', 737), ('V', 675), ('W', 1040), ('X', 724), ('Y', 635), ('Z', 693), ('[', 376), ('\\', 550),
    (']', 376), ('a', 556), ('b', 593), ('c', 514), ('d', 587), ('e', 559), ('f', 508), ('g', 531), ('h', 578), ('i', 280),
    ('j', 403), ('k', 540), ('l', 274), ('m', 777), ('n', 523), ('o', 526), ('p', 535), ('q', 520), ('r', 480), ('s', 487),
    ('t', 471), ('u', 520), ('v', 486), ('w', 684), ('x', 590), ('y', 553), ('z', 538), ('~', 610), ('´', 556), ('Ó', 798),
    ('×', 610), ('Ø', 798), ('ã', 556), ('ç', 514), ('\u{00E9}', 559), ('ü', 520), ('\u{0158}', 640), ('\u{0159}', 480), ('\u{017E}', 538), ('\u{03BC}', 520),
    ('\u{03C4}', 471), ('\u{2013}', 441), ('\u{2018}', 226), ('\u{2019}', 226), ('\u{201C}', 434), ('\u{201D}', 434), ('\u{201E}', 430), ('\u{2022}', 610), ('\u{2026}', 675), ('\u{221A}', 607),
];

/// Verdana (also italic), from PowerPoint's PDF export.
#[rustfmt::skip]
const VERDANA_REGULAR: &[(char, u16)] = &[
    (' ', 352), ('!', 394), ('"', 459), ('#', 818), ('$', 636), ('%', 1076), ('&', 727), ('\'', 269), ('(', 454), (')', 454),
    ('*', 636), ('+', 818), (',', 364), ('-', 454), ('.', 364), ('/', 454), ('0', 636), ('1', 636), ('2', 636), ('3', 636),
    ('4', 636), ('5', 636), ('6', 636), ('7', 636), ('8', 636), ('9', 636), (':', 454), (';', 454), ('<', 818), ('=', 818),
    ('>', 818), ('?', 545), ('@', 1000), ('A', 684), ('B', 686), ('C', 698), ('D', 771), ('E', 632), ('F', 575), ('G', 775),
    ('H', 751), ('I', 421), ('J', 455), ('K', 693), ('L', 557), ('M', 843), ('N', 748), ('O', 787), ('P', 603), ('Q', 787),
    ('R', 695), ('S', 684), ('T', 616), ('U', 732), ('V', 684), ('W', 989), ('X', 685), ('Y', 615), ('Z', 685), ('[', 454),
    (']', 454), ('_', 636), ('a', 601), ('b', 623), ('c', 521), ('d', 623), ('e', 596), ('f', 352), ('g', 623), ('h', 633),
    ('i', 272), ('j', 344), ('k', 592), ('l', 272), ('m', 973), ('n', 633), ('o', 607), ('p', 623), ('q', 623), ('r', 427),
    ('s', 521), ('t', 394), ('u', 633), ('v', 592), ('w', 818), ('x', 592), ('y', 592), ('z', 525), ('~', 818), ('§', 636),
    ('©', 1000), ('®', 1000), ('\u{041A}', 693), ('\u{0420}', 603), ('\u{0430}', 601), ('\u{0433}', 471), ('\u{0434}', 622), ('\u{0435}', 596), ('\u{0438}', 640), ('\u{043E}', 607),
    ('\u{0440}', 623), ('\u{0442}', 496), ('\u{044F}', 600), ('\u{2013}', 636), ('\u{2018}', 269), ('\u{2019}', 269), ('\u{201C}', 459), ('\u{201D}', 459), ('\u{2022}', 545), ('\u{2026}', 818),
    ('\u{25CA}', 818), ('\u{25E6}', 355),
];

/// Verdana Bold (also bold italic), from PowerPoint's PDF export.
#[rustfmt::skip]
const VERDANA_BOLD: &[(char, u16)] = &[
    (' ', 342), ('!', 402), ('"', 587), ('#', 867), ('$', 711), ('%', 1272), ('&', 862), ('\'', 332), ('(', 543), (')', 543),
    ('*', 711), ('+', 867), (',', 361), ('-', 480), ('.', 361), ('/', 689), ('0', 711), ('1', 711), ('2', 711), ('3', 711),
    ('4', 711), ('5', 711), ('6', 711), ('7', 711), ('8', 711), ('9', 711), (':', 402), (';', 402), ('=', 867), ('?', 617),
    ('@', 964), ('A', 776), ('B', 762), ('C', 724), ('D', 830), ('E', 683), ('F', 650), ('G', 811), ('H', 837), ('I', 546),
    ('J', 555), ('K', 771), ('L', 637), ('M', 948), ('N', 847), ('O', 850), ('P', 733), ('Q', 850), ('R', 782), ('S', 710),
    ('T', 682), ('U', 812), ('V', 764), ('W', 1128), ('X', 764), ('Y', 737), ('Z', 692), ('_', 711), ('a', 668), ('b', 699),
    ('c', 588), ('d', 699), ('e', 664), ('f', 422), ('g', 699), ('h', 712), ('i', 342), ('j', 403), ('k', 671), ('l', 342),
    ('m', 1058), ('n', 712), ('o', 687), ('p', 699), ('q', 699), ('r', 497), ('s', 593), ('t', 456), ('u', 712), ('v', 650),
    ('w', 980), ('x', 669), ('y', 651), ('z', 597), ('|', 543), ('§', 711), ('®', 964), ('\u{2013}', 711), ('\u{2018}', 332), ('\u{2019}', 332),
    ('\u{201C}', 587), ('\u{201D}', 587), ('\u{2026}', 1049),
];

/// Arial Black (every style: PowerPoint embeds only the regular face), from PowerPoint's PDF export.
#[rustfmt::skip]
const ARIAL_BLACK: &[(char, u16)] = &[
    (' ', 333), ('!', 333), ('#', 660), ('$', 667), ('%', 1000), ('&', 889), ('\'', 278), ('(', 389), (')', 389), ('*', 556),
    ('+', 660), (',', 333), ('-', 333), ('.', 333), ('/', 278), ('0', 667), ('1', 667), ('2', 667), ('3', 667), ('4', 667),
    ('5', 667), ('6', 667), ('7', 667), ('8', 667), ('9', 667), (':', 333), (';', 333), ('<', 660), ('=', 660), ('>', 660),
    ('?', 611), ('@', 740), ('A', 778), ('B', 778), ('C', 778), ('D', 778), ('E', 722), ('F', 667), ('G', 833), ('H', 833),
    ('I', 389), ('J', 667), ('K', 833), ('L', 667), ('M', 944), ('N', 833), ('O', 833), ('P', 722), ('Q', 833), ('R', 778),
    ('S', 722), ('T', 722), ('U', 833), ('V', 778), ('W', 1000), ('X', 778), ('Y', 778), ('Z', 722), ('_', 500), ('a', 667),
    ('b', 667), ('c', 667), ('d', 667), ('e', 667), ('f', 389), ('g', 667), ('h', 667), ('i', 333), ('j', 333), ('k', 667),
    ('l', 333), ('m', 1000), ('n', 667), ('o', 667), ('p', 667), ('q', 667), ('r', 444), ('s', 611), ('t', 444), ('u', 667),
    ('v', 611), ('w', 944), ('x', 667), ('y', 611), ('z', 556), ('®', 800), ('é', 667), ('\u{2013}', 500), ('\u{2018}', 278), ('\u{2019}', 278),
    ('\u{201C}', 500), ('\u{201D}', 500), ('\u{2022}', 500),
];

/// Tahoma pair kerning in 1/1000 em (positive is looser), from the `TJ` adjustments of PowerPoint's PDF export.
#[rustfmt::skip]
const TAHOMA_KERN: &[((char, char), i16)] = &[
    (('.', ')'), -50), (('.', ','), -63), (('.', '7'), -24), (('4', ','), -9), (('7', ','), -74), (('7', '.'), -74), (('A', 'T'), -56), (('A', 'V'), -26), (('A', 'W'), -23), (('A', 'Y'), -39), (('A', 'v'), -14), (('B', 'T'), -26), (('D', ','), -22), (('D', '.'), -24), (('D', 'T'), -24), (('D', 'Y'), -8), (('F', ','), -135), (('F', 'A'), -46), (('F', 'T'), 12), (('F', 'a'), -46), (('F', 'e'), -23), (('F', 'o'), -23), (('I', 'c'), -12), (('I', 'd'), -9), (('I', 's'), -10), (('K', 'a'), -22), (('K', 'e'), -28), (('K', 'o'), -31), (('K', 'u'), -20), (('L', 'A'), -19), (('L', 'O'), -8), (('L', 'T'), -78), (('L', 'Y'), -74), (('L', 'v'), -54), (('O', ','), -14), (('O', '.'), -15), (('O', 'T'), -22), (('P', ','), -139), (('P', '.'), -138), (('P', 'A'), -22), (('P', 'a'), -22), (('P', 'e'), -23), (('P', 'o'), -23), (('R', 'T'), -25), (('R', 'e'), -18), (('R', 'o'), -18), (('S', 'S'), -12), (('S', 'y'), -13), (('T', ')'), 9), (('T', '.'), -131), (('T', 'A'), -55), (('T', 'C'), -18), (('T', 'O'), -21), (('T', 'a'), -110), (('T', 'e'), -101), (('T', 'o'), -101), (('T', 'r'), -94), (('T', 's'), -82), (('T', 'u'), -94), (('T', 'w'), -94), (('T', 'y'), -94), (('U', ','), -10), (('U', '.'), -8), (('V', ','), -137), (('V', '.'), -131), (('V', 'a'), -47), (('V', 'e'), -40), (('V', 'o'), -47), (('W', '.'), -103), (('W', 'A'), -22), (('W', 'a'), -36), (('W', 'e'), -38), (('W', 'o'), -37), (('W', 'r'), -18), (('Y', ','), -132), (('Y', '.'), -132), (('Y', 'a'), -66), (('Y', 'o'), -61), (('Y', 's'), -52), (('Y', 'u'), -49), (('Z', 'O'), -9), (('Z', 'e'), -27), (('[', 'T'), 10), (('b', ','), -12), (('c', 'T'), -43), (('f', ')'), 49), (('f', ','), -73), (('f', '.'), -75), (('f', 'a'), -11), (('f', 'e'), -10), (('f', 'o'), -9), (('f', 's'), -10), (('f', 'u'), -9), (('f', 'y'), -11), (('h', 'y'), -8), (('k', 'o'), -10), (('m', 'y'), -8), (('n', 'v'), -8), (('n', 'y'), -8), (('o', ','), -14), (('o', '.'), -8), (('o', 'x'), -9), (('p', ','), -13), (('r', ','), -133), (('r', '.'), -133), (('r', 'a'), -17), (('t', 't'), -8), (('t', 'y'), -9), (('v', ','), -85), (('v', '.'), -82), (('v', 'a'), -18), (('v', 'e'), -8), (('v', 'o'), -8), (('w', ','), -33), (('w', '.'), -33), (('w', 'a'), -8), (('x', 'c'), -8), (('x', 'e'), -12), (('x', 'o'), -10), (('y', ','), -88), (('y', '.'), -86), (('y', 'a'), -18), (('y', 'e'), -8), (('y', 'o'), -8),
];

/// Verdana pair kerning in 1/1000 em (positive is looser), from the `TJ` adjustments of PowerPoint's PDF export.
#[rustfmt::skip]
const VERDANA_KERN: &[((char, char), i16)] = &[
    (('.', ','), -64), (('A', 'T'), -62), (('D', '.'), -24), (('D', 'T'), -26), (('F', 'A'), -50), (('F', 'T'), 14), (('F', 'e'), -28), (('F', 'o'), -25), (('K', 'a'), -28), (('K', 'e'), -33), (('L', 'C'), -10), (('O', ','), -14), (('O', '.'), -15), (('O', 'T'), -26), (('P', 'A'), -24), (('P', 'a'), -23), (('P', 'e'), -24), (('P', 'o'), -23), (('R', 'a'), -19), (('R', 'e'), -24), (('R', 'o'), -23), (('R', 'u'), -10), (('S', '.'), -8), (('S', 'A'), -9), (('S', 'w'), -14), (('S', 'y'), -14), (('T', ','), -142), (('T', 'A'), -60), (('T', 'C'), -17), (('T', 'G'), -18), (('T', 'O'), -25), (('T', 'a'), -114), (('T', 'e'), -106), (('T', 'o'), -107), (('T', 'r'), -96), (('T', 'u'), -98), (('T', 'w'), -98), (('U', '.'), -12), (('V', 'a'), -49), (('V', 'o'), -48), (('W', 'A'), -21), (('W', 'a'), -49), (('W', 'e'), -49), (('W', 'o'), -49), (('W', 'r'), -28), (('Y', 'o'), -64), (('a', 'v'), -8), (('b', ','), -14), (('b', '.'), -9), (('f', ','), -65), (('h', 'y'), -8), (('i', 'x'), 9), (('k', 'e'), -11), (('k', 'o'), -12), (('n', 'v'), -10), (('n', 'y'), -9), (('o', ','), -9), (('o', 'x'), -10), (('p', ','), -13), (('r', ','), -143), (('r', '.'), -143), (('r', 'a'), -17), (('v', ','), -91), (('v', '.'), -89), (('v', 'a'), -21), (('v', 'e'), -9), (('v', 'o'), -8), (('w', ','), -34), (('w', '.'), -32), (('x', 'c'), -11), (('x', 'e'), -13), (('y', ','), -93), (('y', '.'), -92), (('y', 'o'), -12),
];

/// Century Gothic pair kerning in 1/1000 em (positive is looser), from the `TJ` adjustments of PowerPoint's PDF export.
#[rustfmt::skip]
const CENTURY_GOTHIC_KERN: &[((char, char), i16)] = &[
    (('(', 'e'), -23), ((',', '0'), -11), (('.', 'S'), -8), (('.', 'c'), -8), (('.', 'o'), -10), (('A', 'R'), 12), (('A', 'c'), 11), (('A', 'g'), 11), (('A', 'l'), 12), (('A', 'n'), 12), (('A', 's'), 12), (('I', 'B'), -8), (('I', 'T'), 14), (('I', 'm'), 12), (('I', 'n'), 13), (('I', 's'), 10), (('M', 'B'), 8), (('T', 'r'), -12), (('U', 'n'), -15), (('U', 's'), -8), (('V', 'a'), -9), (('W', 'e'), -32), (('W', 'h'), -30), (('W', 'i'), -28), (('i', 'a'), 8), (('i', 'b'), 11), (('i', 't'), 9), (('i', 'x'), 9), (('i', 'z'), 10), (('j', 'u'), 8), (('l', ','), 10), (('o', 'a'), -8), (('v', 'i'), 8), (('w', 'w'), -11),
];

/// Trebuchet MS pair kerning in 1/1000 em (positive is looser), from the `TJ` adjustments of PowerPoint's PDF export.
#[rustfmt::skip]
const TREBUCHET_KERN: &[((char, char), i16)] = &[
    (('A', 'w'), -46), (('P', 'A'), -109), (('P', 'a'), -48), (('P', 'e'), -49), (('P', 'o'), -49), (('P', 'r'), -48), (('R', 'e'), -41), (('R', 'o'), -42), (('R', 'u'), -28), (('T', 'e'), -126), (('T', 'o'), -126), (('T', 'r'), -111), (('T', 'w'), -139), (('W', 'a'), -56), (('W', 'e'), -47), (('W', 'i'), -13), (('W', 'o'), -48), (('Y', 'o'), -115), (('r', ','), -139), (('w', '.'), -102), (('y', ','), -120), (('y', '.'), -122),
];

/// Trebuchet MS Bold pair kerning in 1/1000 em (positive is looser), from the `TJ` adjustments of PowerPoint's PDF export.
#[rustfmt::skip]
const TREBUCHET_BOLD_KERN: &[((char, char), i16)] = &[
    (('F', 'a'), -42), (('F', 'o'), -46), (('F', 'u'), -46), (('P', 'e'), -46), (('T', 'a'), -111), (('T', 'e'), -111), (('r', 'a'), -31), (('v', 'i'), 27),
];

/// Garamond pair kerning in 1/1000 em (positive is looser), from the `TJ` adjustments of PowerPoint's PDF export.
#[rustfmt::skip]
const GARAMOND_KERN: &[((char, char), i16)] = &[
    (('A', 'C'), -36), (('A', 'G'), -37), (('A', 'O'), -36), (('A', 'W'), -90), (('A', 'u'), -17), (('A', 'v'), -55), (('A', 'w'), -37), (('B', '.'), -57), (('C', '.'), -19), (('D', 'A'), -48), (('D', 'V'), -29), (('F', 'A'), -64), (('F', 'a'), -25), (('F', 'e'), -43), (('F', 'o'), -38), (('F', 'r'), -12), (('J', '.'), -84), (('J', 'a'), -28), (('J', 'e'), -30), (('J', 'o'), -28), (('J', 'u'), -24), (('K', 'a'), 24), (('K', 'u'), -14), (('O', 'A'), -64), (('P', 'a'), -31), (('P', 'e'), -30), (('P', 'o'), -38), (('R', 'O'), -26), (('R', 'T'), -13), (('R', 'U'), -20), (('R', 'e'), -25), (('R', 'o'), -25), (('R', 'u'), -25), (('S', ','), -39), (('S', '.'), -37), (('T', 'A'), -27), (('T', 'a'), -44), (('T', 'e'), -56), (('T', 'h'), 14), (('T', 'o'), -76), (('T', 'r'), -50), (('T', 'u'), -43), (('U', '.'), -93), (('V', 'A'), -97), (('V', 'O'), -24), (('V', 'a'), -62), (('V', 'e'), -76), (('W', ','), -147), (('W', 'A'), -80), (('W', 'a'), -77), (('W', 'e'), -83), (('W', 'o'), -81), (('W', 'r'), -43), (('Y', 'e'), -76), (('a', 'v'), -12), (('a', 'w'), -12), (('a', 'y'), -12), (('b', '.'), -42), (('b', 'y'), -12), (('c', ','), -28), (('c', '.'), -24), (('c', 'h'), -12), (('c', 'k'), -13), (('e', ','), -13), (('e', '.'), -19), (('e', 'p'), 10), (('f', 'l'), 18), (('g', '.'), -44), (('g', 'a'), 20), (('g', 'e'), 16), (('g', 'g'), 40), (('g', 'o'), 25), (('g', 'r'), 24), (('g', 'y'), 36), (('h', 'y'), -18), (('i', 'v'), -13), (('k', 'e'), -13), (('m', 'u'), -11), (('m', 'y'), -12), (('n', 'u'), -12), (('n', 'v'), -12), (('o', ','), -44), (('o', '.'), -49), (('o', 'v'), -12), (('o', 'w'), -13), (('o', 'x'), -18), (('o', 'y'), -18), (('p', ','), -50), (('p', '.'), -40), (('r', ','), -22), (('r', '.'), -38), (('r', ':'), 26), (('r', 'm'), 37), (('r', 'n'), 21), (('r', 'p'), 12), (('r', 'r'), 26), (('r', 't'), 20), (('r', 'u'), 31), (('r', 'v'), 39), (('r', 'y'), 30), (('s', ','), -30), (('s', '.'), -39), (('v', '.'), -113), (('v', 'a'), -19), (('v', 'e'), -19), (('v', 'o'), -19), (('w', ','), -109), (('w', '.'), -113), (('w', 'a'), -14), (('w', 'e'), -14), (('w', 'o'), -26), (('x', 'c'), -24), (('x', 'e'), -17), (('y', ','), -83), (('y', '.'), -83), (('y', 'd'), -17),
];

/// Garamond Bold pair kerning in 1/1000 em, measured the same way.
#[rustfmt::skip]
const GARAMOND_BOLD_KERN: &[((char, char), i16)] = &[
    (('A', 'v'), -18), (('D', '.'), -34), (('D', 'A'), -36), (('F', 'A'), -71), (('F', 'a'), -40), (('F', 'e'), -29), (('F', 'l'), 19), (('F', 'r'), -18), (('L', 'T'), -18), (('N', 'A'), -20), (('O', 'A'), -36), (('O', 'T'), -20), (('O', 'W'), -21), (('P', 'A'), -72), (('P', 'a'), -27), (('P', 'e'), -18), (('P', 'o'), -18), (('R', 'T'), -20), (('R', 'Y'), -41), (('R', 'a'), 9), (('R', 'e'), -10), (('R', 'o'), -13), (('R', 'u'), -17), (('S', ','), 16), (('T', ':'), -48), (('T', 'A'), -76), (('T', 'C'), -18), (('T', 'a'), -83), (('T', 'e'), -84), (('T', 'h'), 9), (('T', 'o'), -93), (('T', 'r'), -57), (('T', 'u'), -39), (('T', 'w'), -35), (('T', 'y'), -28), (('V', 'a'), -93), (('V', 'e'), -82), (('V', 'i'), -9), (('W', 'A'), -9), (('W', 'a'), -67), (('W', 'e'), -57), (('W', 'h'), 17), (('W', 'i'), -10), (('W', 'o'), -57), (('Y', 'o'), -81), (('a', 'b'), -18), (('a', 'g'), 19), (('a', 'v'), -10), (('a', 'w'), -9), (('e', 'b'), -19), (('f', 'a'), 10), (('f', 'f'), 19), (('f', 'l'), 41), (('f', 'o'), 10), (('g', ','), -21), (('g', 'g'), -18), (('g', 'r'), 15), (('g', 'y'), 32), (('h', 'y'), -15), (('i', 'v'), -16), (('k', 'e'), -18), (('l', 'y'), 9), (('m', 'y'), -18), (('n', 'u'), -9), (('n', 'v'), -17), (('n', 'y'), -16), (('o', 'g'), -18), (('o', 'v'), -18), (('o', 'w'), -11), (('o', 'x'), -18), (('r', ','), -33), (('r', '.'), -40), (('r', 'e'), 9), (('r', 'k'), 10), (('r', 'm'), 40), (('r', 'n'), 39), (('r', 'o'), 9), (('r', 'r'), 33), (('r', 's'), 16), (('r', 't'), 33), (('r', 'u'), 32), (('r', 'v'), 40), (('r', 'y'), 40), (('v', 'a'), -25), (('v', 'e'), -16), (('v', 'o'), -25), (('w', '.'), -73), (('w', 'a'), -25), (('w', 'c'), -17), (('w', 'e'), -8), (('w', 'o'), -19), (('x', 'c'), -14), (('x', 'e'), -19), (('y', ','), -79), (('y', 'c'), -19), (('y', 'd'), -19), (('y', 'e'), -17), (('y', 'o'), -26), (('z', 'e'), -17),
];

/// Arial Black pair kerning in 1/1000 em (positive is looser), from the `TJ` adjustments of
/// PowerPoint's PDF export (no other spacing: `Tc` and `Tw` are 0). Pairs ending in a space are
/// left out: a kern there would widen a line that ends after it.
#[rustfmt::skip]
const ARIAL_BLACK_KERN: &[((char, char), i16)] = &[
    (('A', 'p'), 16), (('F', 'o'), -34), (('P', 'a'), -17), (('P', 'e'), -28), (('T', 'O'), -34), (('T', 'a'), -52),
    (('T', 'e'), -60), (('T', 'r'), -42), (('W', 'e'), -26), (('Y', 'o'), -86), (('a', 't'), -18), (('c', 'h'), -19),
    (('c', 'y'), -20), (('e', 'b'), -11), (('e', 'g'), 23), (('f', 'e'), -17), (('f', 'f'), 23), (('f', 'o'), -17),
    (('g', 'y'), 16), (('o', '.'), -16), (('o', 'v'), -35), (('o', 'w'), -20), (('r', 'a'), 18), (('r', 'e'), 14),
    (('r', 'm'), 49), (('r', 'n'), 46), (('r', 'o'), 15), (('r', 'r'), 41), (('r', 's'), 26), (('r', 't'), 50),
    (('r', 'v'), 58), (('r', 'y'), 57), (('w', '.'), -87), (('w', 'a'), -14), (('w', 'e'), -12), (('y', 'e'), -19),
    (('z', 'e'), -11),
];

/// Tahoma, from PowerPoint's PDF export.
#[rustfmt::skip]
const TAHOMA_REGULAR: &[(char, u16)] = &[
    (' ', 313), ('!', 332), ('"', 401), ('#', 728), ('$', 546), ('%', 977), ('&', 674), ('\'', 211), ('(', 383), (')', 383),
    ('*', 546), ('+', 728), (',', 303), ('-', 363), ('.', 303), ('/', 382), ('0', 546), ('1', 546), ('2', 546), ('3', 546),
    ('4', 546), ('5', 546), ('6', 546), ('7', 546), ('8', 546), ('9', 546), (':', 354), (';', 354), ('<', 728), ('=', 728),
    ('>', 728), ('?', 474), ('@', 909), ('A', 600), ('B', 589), ('C', 601), ('D', 678), ('E', 561), ('F', 521), ('G', 667),
    ('H', 675), ('I', 373), ('J', 417), ('K', 588), ('L', 498), ('M', 771), ('N', 667), ('O', 708), ('P', 551), ('Q', 708),
    ('R', 621), ('S', 557), ('T', 584), ('U', 656), ('V', 597), ('W', 902), ('X', 581), ('Y', 576), ('Z', 559), ('[', 383),
    ('\\', 382), (']', 383), ('_', 546), ('a', 525), ('b', 553), ('c', 461), ('d', 553), ('e', 526), ('f', 318), ('g', 553),
    ('h', 558), ('i', 229), ('j', 282), ('k', 498), ('l', 229), ('m', 840), ('n', 558), ('o', 543), ('p', 553), ('q', 553),
    ('r', 360), ('s', 446), ('t', 334), ('u', 558), ('v', 498), ('w', 742), ('x', 495), ('y', 498), ('z', 444), ('{', 480),
    ('|', 382), ('}', 480), ('~', 728), ('©', 929), ('«', 573), ('°', 471), ('±', 728), ('»', 573), ('¼', 1000), ('½', 1000),
    ('É', 561), ('Ø', 708), ('à', 525), ('å', 525), ('\u{00E7}', 461), ('è', 526), ('é', 526), ('\u{00EA}', 526), ('î', 229), ('ö', 543),
    ('ø', 543), ('ü', 558), ('\u{0153}', 909), ('\u{03B5}', 455), ('\u{03C0}', 563), ('\u{03C8}', 714), ('\u{2013}', 546), ('\u{2014}', 909), ('\u{2018}', 211), ('\u{2019}', 211),
    ('\u{201C}', 401), ('\u{201D}', 401), ('\u{2022}', 455), ('\u{2026}', 817), ('\u{2191}', 500), ('\u{221A}', 728), ('\u{2264}', 728), ('\u{2265}', 728),
];

/// Tahoma Bold, from PowerPoint's PDF export.
#[rustfmt::skip]
const TAHOMA_BOLD: &[(char, u16)] = &[
    (' ', 293), ('!', 343), ('"', 489), ('#', 818), ('$', 637), ('%', 1199), ('&', 781), ('\'', 275), ('(', 454), (')', 454),
    ('*', 637), ('+', 818), (',', 313), ('-', 431), ('.', 313), ('/', 577), ('0', 637), ('1', 637), ('2', 637), ('3', 637),
    ('4', 637), ('5', 637), ('6', 637), ('7', 637), ('8', 637), ('9', 637), (':', 363), (';', 363), ('<', 818), ('=', 818),
    ('>', 818), ('?', 566), ('@', 920), ('A', 685), ('B', 686), ('C', 667), ('D', 757), ('E', 615), ('F', 581), ('G', 745),
    ('H', 764), ('I', 483), ('J', 500), ('K', 696), ('L', 572), ('M', 893), ('N', 771), ('O', 770), ('P', 657), ('Q', 770),
    ('R', 726), ('S', 633), ('T', 612), ('U', 739), ('V', 675), ('W', 1028), ('X', 685), ('Y', 670), ('Z', 623), ('[', 454),
    (']', 454), ('_', 637), ('a', 599), ('b', 632), ('c', 527), ('d', 629), ('e', 594), ('f', 382), ('g', 629), ('h', 640),
    ('i', 302), ('j', 363), ('k', 603), ('l', 302), ('m', 954), ('n', 640), ('o', 617), ('p', 629), ('q', 629), ('r', 434),
    ('s', 515), ('t', 416), ('u', 640), ('v', 579), ('w', 890), ('x', 605), ('y', 576), ('z', 526), ('{', 623), ('|', 637),
    ('}', 623), ('~', 818), ('©', 929), ('«', 703), ('®', 929), ('°', 520), ('±', 818), ('º', 539), ('½', 1128), ('\u{00D7}', 818),
    ('Ø', 770), ('á', 599), ('è', 594), ('é', 594), ('ï', 302), ('\u{0192}', 637), ('\u{03B1}', 629), ('\u{03B2}', 641), ('\u{03B4}', 617), ('\u{03C1}', 629),
    ('\u{2013}', 637), ('\u{2014}', 909), ('\u{2018}', 275), ('\u{2019}', 275), ('\u{201C}', 489), ('\u{201D}', 489), ('\u{221A}', 818), ('\u{2264}', 818),
];

/// Arial Narrow (also italic: identical widths), from PowerPoint's PDF export.
#[rustfmt::skip]
const ARIAL_NARROW_REGULAR: &[(char, u16)] = &[
    (' ', 228), ('!', 228), ('#', 456), ('$', 456), ('%', 729), ('&', 547), ('\'', 157), ('(', 273), (')', 273), ('*', 319),
    ('+', 479), (',', 228), ('-', 273), ('.', 228), ('/', 228), ('0', 456), ('1', 456), ('2', 456), ('3', 456), ('4', 456),
    ('5', 456), ('6', 456), ('7', 456), ('8', 456), ('9', 456), (':', 228), (';', 228), ('<', 479), ('=', 479), ('>', 479),
    ('?', 456), ('@', 832), ('A', 547), ('B', 547), ('C', 592), ('D', 592), ('E', 547), ('F', 501), ('G', 638), ('H', 592),
    ('I', 228), ('J', 410), ('K', 547), ('L', 456), ('M', 683), ('N', 592), ('O', 638), ('P', 547), ('Q', 638), ('R', 592),
    ('S', 547), ('T', 501), ('U', 592), ('V', 547), ('W', 774), ('X', 547), ('Y', 547), ('Z', 501), ('[', 228), (']', 228),
    ('_', 456), ('a', 456), ('b', 456), ('c', 410), ('d', 456), ('e', 456), ('f', 228), ('g', 456), ('h', 456), ('i', 182),
    ('j', 182), ('k', 410), ('l', 182), ('m', 683), ('n', 456), ('o', 456), ('p', 456), ('q', 456), ('r', 273), ('s', 410),
    ('t', 228), ('u', 456), ('v', 410), ('w', 592), ('x', 410), ('y', 410), ('z', 410), ('{', 274), ('|', 213), ('}', 274),
    ('~', 479), ('ö', 456), ('\u{0394}', 559), ('\u{2013}', 456), ('\u{2014}', 820), ('\u{2018}', 182), ('\u{2019}', 182), ('\u{201C}', 273), ('\u{201D}', 273), ('\u{2022}', 287),
    ('\u{2026}', 820), ('\u{2265}', 549),
];

/// Arial Narrow Bold (also bold italic: identical widths), from PowerPoint's PDF export.
#[rustfmt::skip]
const ARIAL_NARROW_BOLD: &[(char, u16)] = &[
    (' ', 228), ('!', 273), ('"', 389), ('#', 456), ('$', 456), ('%', 729), ('&', 592), ('\'', 195), ('(', 273), (')', 273),
    ('*', 319), ('+', 479), (',', 228), ('-', 273), ('.', 228), ('/', 228), ('0', 456), ('1', 456), ('2', 456), ('3', 456),
    ('4', 456), ('5', 456), ('6', 456), ('7', 456), ('8', 456), ('9', 456), (':', 273), (';', 273), ('<', 479), ('=', 479),
    ('>', 479), ('?', 501), ('@', 800), ('A', 592), ('B', 592), ('C', 592), ('D', 592), ('E', 547), ('F', 501), ('G', 638),
    ('H', 592), ('I', 228), ('J', 456), ('K', 592), ('L', 501), ('M', 683), ('N', 592), ('O', 638), ('P', 547), ('Q', 638),
    ('R', 592), ('S', 547), ('T', 501), ('U', 592), ('V', 547), ('W', 774), ('X', 547), ('Y', 547), ('Z', 501), ('[', 273),
    (']', 273), ('_', 456), ('a', 456), ('b', 501), ('c', 456), ('d', 501), ('e', 456), ('f', 273), ('g', 501), ('h', 501),
    ('i', 228), ('j', 228), ('k', 456), ('l', 228), ('m', 729), ('n', 501), ('o', 501), ('p', 501), ('q', 501), ('r', 319),
    ('s', 456), ('t', 273), ('u', 501), ('v', 456), ('w', 638), ('x', 456), ('y', 456), ('z', 410), ('~', 479), ('Ø', 638),
    ('ü', 501), ('\u{2013}', 456), ('\u{2014}', 820), ('\u{2018}', 228), ('\u{2019}', 228), ('\u{201C}', 410), ('\u{201D}', 410), ('\u{201E}', 410), ('\u{2026}', 820),
];

/// Garamond, from PowerPoint's PDF export.
#[rustfmt::skip]
const GARAMOND_REGULAR: &[(char, u16)] = &[
    (' ', 250), ('!', 219), ('"', 406), ('#', 667), ('$', 448), ('%', 823), ('&', 729), ('\'', 177), ('(', 292), (')', 292),
    ('*', 427), ('+', 667), (',', 219), ('-', 313), ('.', 219), ('/', 500), ('0', 469), ('1', 469), ('2', 469), ('3', 469),
    ('4', 469), ('5', 469), ('6', 469), ('7', 469), ('8', 469), ('9', 469), (':', 219), (';', 219), ('<', 667), ('=', 667),
    ('>', 667), ('?', 365), ('@', 917), ('A', 677), ('B', 615), ('C', 635), ('D', 771), ('E', 656), ('F', 563), ('G', 771),
    ('H', 760), ('I', 354), ('J', 333), ('K', 740), ('L', 573), ('M', 833), ('N', 771), ('O', 781), ('P', 563), ('Q', 771),
    ('R', 625), ('S', 479), ('T', 615), ('U', 708), ('V', 677), ('W', 885), ('X', 698), ('Y', 656), ('Z', 656), ('[', 271),
    (']', 271), ('_', 500), ('a', 406), ('b', 510), ('c', 417), ('d', 500), ('e', 417), ('f', 323), ('g', 448), ('h', 510),
    ('i', 229), ('j', 229), ('k', 469), ('l', 229), ('m', 771), ('n', 510), ('o', 510), ('p', 510), ('q', 490), ('r', 333),
    ('s', 365), ('t', 292), ('u', 490), ('v', 469), ('w', 667), ('x', 458), ('y', 417), ('z', 427), ('~', 667), ('µ', 500),
    ('½', 813), ('é', 417), ('÷', 549), ('\u{03BC}', 532), ('\u{2013}', 500), ('\u{2018}', 219), ('\u{2019}', 219), ('\u{201C}', 448), ('\u{201D}', 448), ('\u{2022}', 354),
    ('\u{2264}', 667), ('\u{2265}', 667),
];

/// Garamond Bold (also bold italic), from PowerPoint's PDF export.
#[rustfmt::skip]
const GARAMOND_BOLD: &[(char, u16)] = &[
    (' ', 250), ('!', 260), ('#', 667), ('$', 469), ('%', 833), ('&', 802), ('\'', 281), ('(', 354), (')', 354), ('*', 490),
    ('+', 667), (',', 260), ('-', 333), ('.', 260), ('/', 552), ('0', 469), ('1', 396), ('2', 469), ('3', 469), ('4', 469),
    ('5', 469), ('6', 469), ('7', 469), ('8', 469), ('9', 469), (':', 260), (';', 260), ('=', 667), ('>', 667), ('?', 417),
    ('A', 656), ('B', 677), ('C', 677), ('D', 781), ('E', 708), ('F', 615), ('G', 729), ('H', 865), ('I', 396), ('J', 375),
    ('K', 677), ('L', 635), ('M', 917), ('N', 844), ('O', 792), ('P', 615), ('Q', 792), ('R', 698), ('S', 510), ('T', 688),
    ('U', 760), ('V', 667), ('W', 896), ('X', 688), ('Y', 656), ('a', 479), ('b', 552), ('c', 469), ('d', 552), ('e', 469),
    ('f', 302), ('g', 542), ('h', 552), ('i', 281), ('j', 260), ('k', 531), ('l', 260), ('m', 844), ('n', 552), ('o', 521),
    ('p', 552), ('q', 552), ('r', 344), ('s', 417), ('t', 313), ('u', 552), ('v', 458), ('w', 708), ('x', 500), ('y', 469),
    ('z', 469), ('\u{2013}', 500), ('\u{2018}', 250), ('\u{2019}', 250), ('\u{201C}', 490), ('\u{201D}', 490), ('\u{2264}', 667),
];

/// Garamond Italic, from PowerPoint's PDF export.
#[rustfmt::skip]
const GARAMOND_ITALIC: &[(char, u16)] = &[
    (' ', 250), ('(', 271), (')', 271), (',', 219), ('-', 260), ('.', 219), ('0', 469), ('1', 469), ('2', 469), ('3', 469),
    ('4', 469), ('6', 469), ('7', 469), ('8', 469), ('9', 469), (':', 219), ('A', 760), ('B', 563), ('C', 625), ('D', 729),
    ('E', 688), ('F', 573), ('G', 708), ('H', 771), ('I', 323), ('J', 323), ('K', 594), ('L', 635), ('M', 823), ('N', 781),
    ('O', 677), ('P', 531), ('Q', 688), ('R', 625), ('S', 500), ('T', 583), ('U', 719), ('V', 802), ('W', 885), ('a', 406),
    ('b', 406), ('c', 271), ('d', 406), ('e', 292), ('f', 219), ('g', 323), ('h', 417), ('i', 229), ('j', 208), ('k', 521),
    ('l', 219), ('m', 625), ('n', 427), ('o', 354), ('p', 406), ('q', 427), ('r', 302), ('s', 292), ('t', 250), ('u', 427),
    ('v', 344), ('w', 531), ('x', 500), ('y', 333), ('z', 417), ('\u{201C}', 417), ('\u{201D}', 417),
];

/// Georgia, from PowerPoint's PDF export.
#[rustfmt::skip]
const GEORGIA_REGULAR: &[(char, u16)] = &[
    (' ', 241), ('(', 375), (')', 375), ('*', 472), ('+', 643), (',', 270), ('-', 374), ('.', 270), ('/', 469), ('0', 614),
    ('1', 430), ('2', 559), ('3', 552), ('4', 565), ('5', 528), ('7', 502), ('8', 596), ('9', 566), (':', 313), (';', 313),
    ('=', 643), ('A', 671), ('B', 654), ('C', 642), ('D', 749), ('E', 653), ('F', 599), ('G', 725), ('H', 815), ('I', 390),
    ('J', 518), ('K', 694), ('L', 604), ('M', 927), ('N', 767), ('O', 744), ('P', 610), ('Q', 744), ('R', 702), ('S', 561),
    ('T', 619), ('U', 756), ('V', 667), ('W', 976), ('X', 710), ('a', 504), ('b', 560), ('c', 454), ('d', 574), ('e', 483),
    ('f', 325), ('g', 509), ('h', 582), ('i', 293), ('j', 292), ('k', 536), ('l', 286), ('m', 881), ('n', 591), ('o', 539),
    ('p', 571), ('q', 560), ('r', 410), ('s', 432), ('t', 345), ('u', 575), ('v', 497), ('w', 737), ('x', 505), ('y', 492),
    ('»', 581), ('\u{2013}', 643), ('\u{201C}', 410), ('\u{201D}', 410), ('\u{2022}', 393), ('\u{2026}', 807),
];

/// Georgia Bold, from PowerPoint's PDF export.
#[rustfmt::skip]
const GEORGIA_BOLD: &[(char, u16)] = &[
    (' ', 254), ('!', 376), ('(', 447), (')', 447), ('+', 703), (',', 328), ('-', 379), ('.', 328), ('/', 472), ('0', 701),
    ('1', 490), ('2', 626), ('3', 625), ('4', 649), ('5', 599), ('7', 554), ('8', 676), ('9', 648), (':', 367), (';', 367),
    ('<', 703), ('=', 703), ('>', 703), ('?', 548), ('@', 967), ('A', 758), ('B', 757), ('C', 715), ('D', 834), ('E', 721),
    ('F', 671), ('G', 807), ('H', 913), ('I', 446), ('K', 817), ('L', 686), ('M', 1023), ('N', 839), ('O', 820), ('P', 701),
    ('Q', 820), ('R', 797), ('S', 649), ('T', 684), ('U', 833), ('V', 762), ('W', 1126), ('X', 809), ('Z', 689), ('a', 596),
    ('b', 646), ('c', 531), ('d', 663), ('e', 572), ('f', 393), ('g', 577), ('h', 680), ('i', 354), ('j', 346), ('k', 632),
    ('l', 344), ('m', 1016), ('n', 690), ('o', 636), ('p', 658), ('q', 648), ('r', 520), ('s', 513), ('t', 397), ('u', 677),
    ('v', 567), ('w', 863), ('x', 588), ('y', 562), ('z', 525), ('|', 388), ('~', 703), ('\u{03BB}', 528), ('\u{2013}', 703), ('\u{2019}', 269),
    ('\u{201C}', 519), ('\u{201D}', 519), ('\u{2026}', 942), ('\u{221A}', 717),
];

/// Georgia Italic, from PowerPoint's PDF export.
#[rustfmt::skip]
const GEORGIA_ITALIC: &[(char, u16)] = &[
    (' ', 241), ('(', 375), (')', 375), (',', 270), ('-', 374), ('3', 552), (':', 384), ('B', 654), ('C', 642), ('D', 749),
    ('E', 653), ('H', 815), ('L', 604), ('M', 927), ('N', 767), ('O', 730), ('P', 610), ('Q', 730), ('R', 702), ('S', 561),
    ('T', 619), ('a', 573), ('b', 554), ('c', 454), ('d', 575), ('e', 472), ('f', 329), ('g', 573), ('h', 563), ('i', 297),
    ('k', 528), ('l', 285), ('m', 879), ('n', 590), ('o', 537), ('p', 578), ('r', 461), ('s', 431), ('t', 347), ('u', 575),
    ('v', 538), ('y', 560), ('\u{2019}', 195), ('\u{2026}', 807),
];

/// Georgia Bold Italic, from PowerPoint's PDF export.
#[rustfmt::skip]
const GEORGIA_BOLD_ITALIC: &[(char, u16)] = &[
    (' ', 254), ('*', 482), ('+', 703), ('.', 328), ('/', 472), ('3', 625), (':', 367), (';', 367), ('=', 703), ('>', 703),
    ('?', 548), ('A', 758), ('B', 759), ('C', 715), ('D', 834), ('E', 721), ('G', 807), ('H', 913), ('I', 451), ('K', 817),
    ('L', 686), ('M', 1033), ('N', 830), ('O', 820), ('P', 706), ('R', 797), ('S', 653), ('T', 684), ('W', 1126), ('a', 660),
    ('b', 649), ('c', 536), ('d', 663), ('e', 557), ('f', 381), ('g', 649), ('h', 675), ('i', 366), ('j', 365), ('k', 641),
    ('l', 354), ('m', 1002), ('n', 690), ('o', 636), ('p', 663), ('q', 650), ('r', 534), ('s', 517), ('t', 417), ('u', 685),
    ('v', 612), ('w', 934), ('x', 583), ('y', 669), ('\u{201C}', 519), ('\u{201D}', 519),
];

/// Book Antiqua, from PowerPoint's PDF export.
#[rustfmt::skip]
const BOOK_ANTIQUA_REGULAR: &[(char, u16)] = &[
    (' ', 250), ('!', 278), ('"', 371), ('#', 606), ('$', 500), ('%', 840), ('&', 778), ('\'', 208), ('(', 333), (')', 333),
    ('*', 389), ('+', 606), (',', 250), ('-', 333), ('.', 250), ('/', 606), ('0', 500), ('1', 500), ('2', 500), ('3', 500),
    ('4', 500), ('5', 500), ('6', 500), ('7', 500), ('8', 500), ('9', 500), (':', 250), (';', 250), ('<', 606), ('=', 606),
    ('>', 606), ('?', 444), ('@', 747), ('A', 778), ('B', 611), ('C', 709), ('D', 774), ('E', 611), ('F', 556), ('G', 763),
    ('H', 832), ('I', 337), ('J', 333), ('K', 726), ('L', 611), ('M', 946), ('N', 831), ('O', 786), ('P', 604), ('Q', 786),
    ('R', 668), ('S', 525), ('T', 613), ('U', 778), ('V', 722), ('W', 1000), ('X', 667), ('Y', 667), ('Z', 667), ('[', 333),
    (']', 333), ('_', 500), ('a', 500), ('b', 553), ('c', 444), ('d', 611), ('e', 479), ('f', 333), ('g', 556), ('h', 582),
    ('i', 291), ('j', 234), ('k', 556), ('l', 291), ('m', 883), ('n', 582), ('o', 546), ('p', 601), ('q', 560), ('r', 395),
    ('s', 424), ('t', 326), ('u', 603), ('v', 565), ('w', 834), ('x', 516), ('y', 556), ('z', 500), ('~', 606), ('Ø', 833),
    ('\u{2013}', 500), ('\u{2018}', 278), ('\u{2019}', 278), ('\u{201C}', 500), ('\u{201D}', 500), ('\u{2022}', 606),
];

/// Book Antiqua Bold, from PowerPoint's PDF export.
#[rustfmt::skip]
const BOOK_ANTIQUA_BOLD: &[(char, u16)] = &[
    (' ', 250), ('!', 278), ('$', 500), ('%', 889), ('&', 833), ('(', 333), (')', 333), ('*', 444), ('+', 606), (',', 250),
    ('-', 333), ('.', 250), ('/', 296), ('0', 500), ('1', 500), ('2', 500), ('3', 500), ('4', 500), ('5', 500), ('6', 500),
    ('7', 500), ('8', 500), ('9', 500), (':', 250), (';', 250), ('<', 606), ('=', 606), ('>', 606), ('?', 444), ('@', 747),
    ('A', 778), ('B', 667), ('C', 722), ('D', 833), ('E', 611), ('F', 556), ('G', 833), ('H', 833), ('I', 389), ('J', 389),
    ('K', 778), ('L', 611), ('M', 1000), ('N', 833), ('O', 833), ('P', 611), ('Q', 833), ('R', 722), ('S', 611), ('T', 667),
    ('U', 778), ('V', 778), ('W', 1000), ('X', 667), ('Y', 667), ('a', 500), ('b', 611), ('c', 444), ('d', 611), ('e', 500),
    ('f', 389), ('g', 556), ('h', 611), ('i', 333), ('j', 333), ('k', 611), ('l', 333), ('m', 889), ('n', 611), ('o', 556),
    ('p', 611), ('q', 611), ('r', 389), ('s', 444), ('t', 333), ('u', 611), ('v', 556), ('w', 833), ('x', 500), ('y', 556),
    ('z', 500), ('~', 606), ('±', 549), ('\u{2013}', 500), ('\u{2018}', 278), ('\u{2019}', 278), ('\u{201C}', 500), ('\u{201D}', 500),
];

/// Book Antiqua Italic, from PowerPoint's PDF export.
#[rustfmt::skip]
const BOOK_ANTIQUA_ITALIC: &[(char, u16)] = &[
    (' ', 250), ('#', 606), ('$', 500), ('&', 778), ('(', 333), (')', 333), ('+', 606), (',', 250), ('.', 250), ('/', 296),
    ('0', 500), ('1', 500), ('2', 500), ('5', 500), ('7', 500), ('9', 500), (':', 250), ('?', 500), ('A', 722), ('B', 611),
    ('C', 667), ('D', 778), ('E', 611), ('F', 556), ('G', 722), ('H', 778), ('I', 333), ('K', 667), ('L', 556), ('M', 944),
    ('N', 778), ('O', 778), ('P', 611), ('Q', 778), ('R', 667), ('S', 556), ('T', 611), ('U', 778), ('V', 722), ('W', 944),
    ('X', 722), ('Y', 667), ('_', 500), ('a', 444), ('b', 463), ('c', 407), ('d', 500), ('e', 389), ('f', 278), ('g', 500),
    ('h', 500), ('i', 278), ('j', 278), ('k', 444), ('l', 278), ('m', 778), ('n', 556), ('o', 444), ('p', 500), ('q', 463),
    ('r', 389), ('s', 389), ('t', 333), ('u', 556), ('v', 500), ('w', 722), ('x', 500), ('y', 500), ('z', 444), ('\u{2019}', 278),
    ('\u{201C}', 500), ('\u{201D}', 500),
];

/// Book Antiqua Bold Italic, from PowerPoint's PDF export.
#[rustfmt::skip]
const BOOK_ANTIQUA_BOLD_ITALIC: &[(char, u16)] = &[
    (' ', 250), ('!', 333), ('$', 500), ('%', 889), ('&', 833), ('(', 333), (')', 333), ('*', 444), ('+', 606), (',', 250),
    ('-', 389), ('.', 250), ('/', 315), ('0', 500), ('1', 500), ('2', 500), ('3', 500), ('4', 500), ('5', 500), ('6', 500),
    ('7', 500), ('8', 500), ('9', 500), (':', 250), ('?', 444), ('@', 833), ('A', 722), ('B', 667), ('C', 685), ('D', 778),
    ('E', 611), ('F', 556), ('G', 778), ('H', 778), ('I', 389), ('J', 389), ('K', 722), ('L', 611), ('M', 944), ('N', 778),
    ('O', 833), ('P', 667), ('Q', 833), ('R', 722), ('S', 556), ('T', 611), ('U', 778), ('V', 667), ('W', 1000), ('Y', 611),
    ('a', 556), ('b', 537), ('c', 444), ('d', 556), ('e', 444), ('f', 333), ('g', 500), ('h', 556), ('i', 333), ('j', 333),
    ('k', 556), ('l', 333), ('m', 833), ('n', 556), ('o', 556), ('p', 556), ('q', 537), ('r', 389), ('s', 444), ('t', 389),
    ('u', 556), ('v', 556), ('w', 833), ('x', 500), ('y', 556), ('z', 500), ('~', 606), ('\u{2013}', 500),
];

/// Aptos, from PowerPoint's PDF export.
#[rustfmt::skip]
const APTOS_REGULAR: &[(char, u16)] = &[
    (' ', 203), ('%', 826), ('+', 534), (',', 286), ('-', 340), ('.', 286), ('/', 339), ('0', 534), ('1', 534), ('2', 534),
    ('3', 534), ('4', 534), ('5', 534), ('6', 534), ('7', 534), ('8', 534), ('9', 534), (':', 286), ('A', 589), ('B', 604),
    ('C', 692), ('D', 686), ('E', 556), ('F', 524), ('G', 708), ('H', 707), ('I', 260), ('L', 500), ('M', 790), ('N', 706),
    ('O', 732), ('P', 577), ('Q', 732), ('R', 606), ('S', 566), ('T', 479), ('U', 681), ('V', 585), ('W', 892), ('X', 553),
    ('Y', 540), ('a', 531), ('b', 561), ('c', 525), ('d', 561), ('e', 527), ('f', 301), ('g', 484), ('h', 551), ('i', 239),
    ('k', 487), ('l', 260), ('m', 853), ('n', 551), ('o', 552), ('p', 561), ('q', 561), ('r', 334), ('s', 486), ('t', 323),
    ('u', 559), ('v', 452), ('w', 721), ('x', 442), ('y', 452), ('z', 438), ('\u{2014}', 920),
];

/// Aptos Bold (also bold italic), from PowerPoint's PDF export.
#[rustfmt::skip]
const APTOS_BOLD: &[(char, u16)] = &[
    (' ', 203), ('0', 534), ('1', 534), ('2', 534), ('3', 534), ('4', 534), ('5', 534), ('6', 534), ('8', 534), ('9', 534),
    ('B', 619), ('T', 505), ('d', 586), ('e', 556), ('l', 296), ('o', 573), ('t', 355), ('x', 495),
];

/// Aptos Italic, from PowerPoint's PDF export.
#[rustfmt::skip]
const APTOS_ITALIC: &[(char, u16)] = &[
    ('a', 532), ('c', 530), ('i', 231), ('l', 260), ('t', 313),
];

/// Aptos Display (every style), from PowerPoint's PDF export.
#[rustfmt::skip]
const APTOS_DISPLAY: &[(char, u16)] = &[
    (' ', 193), ('B', 583), ('H', 662), ('I', 235), ('S', 546), ('T', 477), ('W', 886), ('a', 489), ('c', 493), ('d', 519),
    ('e', 494), ('g', 439), ('h', 506), ('i', 210), ('k', 447), ('l', 244), ('m', 800), ('n', 506), ('o', 513), ('r', 310),
    ('s', 463), ('t', 304), ('w', 716),
];

/// Century Gothic, from PowerPoint's PDF export.
#[rustfmt::skip]
const CENTURY_GOTHIC_REGULAR: &[(char, u16)] = &[
    (' ', 277), ('$', 554), ('%', 775), ('&', 757), ('\'', 198), ('(', 369), (')', 369), ('+', 606), (',', 277), ('-', 332),
    ('.', 277), ('/', 437), ('0', 554), ('1', 554), ('2', 554), ('3', 554), ('4', 554), ('5', 554), ('6', 554), ('7', 554),
    ('8', 554), ('9', 554), (':', 277), (';', 277), ('=', 606), ('?', 591), ('@', 867), ('A', 740), ('B', 574), ('C', 813),
    ('D', 744), ('E', 536), ('F', 485), ('G', 872), ('H', 683), ('I', 226), ('J', 482), ('K', 591), ('L', 462), ('M', 919),
    ('N', 740), ('O', 869), ('P', 592), ('Q', 871), ('R', 607), ('S', 498), ('T', 426), ('U', 655), ('V', 702), ('W', 960),
    ('Y', 592), ('Z', 480), ('a', 683), ('b', 682), ('c', 647), ('d', 685), ('e', 650), ('f', 314), ('g', 673), ('h', 610),
    ('i', 200), ('j', 203), ('k', 502), ('l', 200), ('m', 938), ('n', 610), ('o', 655), ('p', 682), ('q', 682), ('r', 301),
    ('s', 388), ('t', 339), ('u', 608), ('v', 554), ('w', 831), ('x', 480), ('y', 536), ('z', 425), ('~', 606), ('\u{2013}', 500),
    ('\u{2019}', 351), ('\u{201C}', 502), ('\u{201D}', 484), ('\u{2022}', 606),
];

/// Century Gothic Bold, from PowerPoint's PDF export.
#[rustfmt::skip]
const CENTURY_GOTHIC_BOLD: &[(char, u16)] = &[
    (' ', 280), ('!', 280), ('#', 600), ('$', 560), ('%', 860), ('&', 680), ('(', 380), (')', 380), ('*', 440), ('+', 600),
    (',', 280), ('-', 420), ('.', 280), ('/', 460), ('0', 560), ('1', 560), ('2', 560), ('3', 560), ('4', 560), ('5', 560),
    ('6', 560), ('7', 560), ('8', 560), ('9', 560), (':', 280), ('<', 600), ('=', 600), ('>', 600), ('?', 560), ('@', 740),
    ('A', 740), ('B', 580), ('C', 780), ('D', 700), ('E', 520), ('F', 480), ('G', 840), ('H', 680), ('I', 280), ('J', 480),
    ('K', 620), ('L', 440), ('M', 900), ('N', 740), ('O', 840), ('P', 560), ('Q', 840), ('R', 580), ('S', 520), ('T', 420),
    ('U', 640), ('V', 700), ('W', 900), ('X', 680), ('Y', 620), ('_', 500), ('a', 660), ('b', 660), ('c', 640), ('d', 660),
    ('e', 640), ('f', 280), ('g', 660), ('h', 600), ('i', 240), ('j', 260), ('k', 580), ('l', 240), ('m', 940), ('n', 600),
    ('o', 640), ('p', 660), ('q', 660), ('r', 320), ('s', 440), ('t', 300), ('u', 600), ('v', 560), ('w', 800), ('x', 560),
    ('y', 580), ('z', 460), ('~', 600), ('±', 549), ('½', 840), ('\u{03A8}', 821), ('\u{2013}', 500), ('\u{2018}', 280), ('\u{2019}', 280), ('\u{201C}', 480),
    ('\u{201D}', 480), ('\u{2022}', 600),
];

/// Century Gothic Italic, from PowerPoint's PDF export.
#[rustfmt::skip]
const CENTURY_GOTHIC_ITALIC: &[(char, u16)] = &[
    (' ', 277), ('!', 295), ('&', 757), ('*', 425), ('+', 606), (',', 277), ('-', 332), ('.', 277), ('/', 437), ('0', 554),
    ('1', 554), ('2', 554), ('3', 554), ('4', 554), ('5', 554), ('6', 554), ('7', 554), ('8', 554), ('9', 554), (':', 277),
    ('=', 606), ('A', 740), ('B', 574), ('C', 813), ('D', 744), ('E', 536), ('F', 485), ('G', 872), ('H', 683), ('I', 226),
    ('J', 482), ('K', 591), ('M', 919), ('N', 740), ('O', 869), ('P', 592), ('R', 607), ('S', 498), ('T', 426), ('U', 655),
    ('V', 702), ('W', 960), ('X', 609), ('Y', 592), ('Z', 480), ('a', 683), ('b', 682), ('c', 647), ('d', 685), ('e', 650),
    ('f', 314), ('g', 673), ('h', 610), ('i', 200), ('j', 203), ('k', 502), ('l', 200), ('m', 938), ('n', 610), ('o', 655),
    ('p', 682), ('r', 301), ('s', 388), ('t', 339), ('u', 608), ('v', 554), ('w', 831), ('x', 480), ('y', 536), ('z', 425),
    ('~', 606), ('\u{2013}', 500), ('\u{2019}', 351), ('\u{201C}', 502), ('\u{201D}', 484),
];

/// Century Gothic Bold Italic, from PowerPoint's PDF export.
#[rustfmt::skip]
const CENTURY_GOTHIC_BOLD_ITALIC: &[(char, u16)] = &[
    (' ', 280), ('(', 380), (')', 380), (',', 280), ('-', 420), ('.', 280), ('/', 460), ('0', 560), ('1', 560), ('4', 560),
    ('5', 560), ('6', 560), ('8', 560), ('9', 560), (':', 280), ('A', 740), ('C', 780), ('D', 700), ('E', 520), ('F', 480),
    ('G', 840), ('H', 680), ('I', 280), ('J', 480), ('K', 620), ('L', 440), ('M', 900), ('P', 560), ('Q', 840), ('R', 580),
    ('S', 520), ('T', 420), ('U', 640), ('V', 700), ('W', 900), ('Y', 620), ('a', 660), ('b', 660), ('c', 640), ('d', 660),
    ('e', 640), ('f', 280), ('g', 660), ('h', 600), ('i', 240), ('j', 260), ('k', 580), ('l', 240), ('m', 940), ('n', 600),
    ('o', 640), ('p', 660), ('q', 660), ('r', 320), ('s', 440), ('t', 300), ('u', 600), ('v', 560), ('w', 800), ('x', 560),
    ('y', 580), ('z', 460), ('\u{2013}', 500), ('\u{2018}', 280), ('\u{201C}', 480), ('\u{201D}', 480),
];

/// Trebuchet MS, from PowerPoint's PDF export.
#[rustfmt::skip]
const TREBUCHET_REGULAR: &[(char, u16)] = &[
    (' ', 301), ('!', 367), ('$', 524), ('%', 600), ('&', 706), ('\'', 160), ('(', 367), (')', 367), ('*', 367), ('+', 524),
    (',', 367), ('-', 367), ('.', 367), ('/', 524), ('0', 524), ('1', 524), ('2', 524), ('3', 524), ('4', 524), ('5', 524),
    ('6', 524), ('7', 524), ('8', 524), ('9', 524), (':', 367), (';', 367), ('<', 524), ('>', 524), ('?', 367), ('@', 771),
    ('A', 590), ('B', 566), ('C', 598), ('D', 613), ('E', 536), ('F', 525), ('G', 676), ('H', 654), ('I', 278), ('J', 477),
    ('K', 576), ('L', 506), ('M', 709), ('N', 638), ('O', 674), ('P', 558), ('Q', 676), ('R', 582), ('S', 481), ('T', 581),
    ('U', 648), ('V', 587), ('W', 852), ('X', 557), ('Y', 570), ('Z', 550), ('a', 525), ('b', 557), ('c', 495), ('d', 557),
    ('e', 545), ('f', 370), ('g', 502), ('h', 546), ('i', 285), ('j', 367), ('k', 504), ('l', 295), ('m', 830), ('n', 546),
    ('o', 537), ('p', 557), ('q', 557), ('r', 389), ('s', 405), ('t', 396), ('u', 546), ('v', 490), ('w', 744), ('x', 501),
    ('y', 493), ('z', 475), ('\u{2013}', 367), ('\u{2019}', 367), ('\u{201C}', 524), ('\u{201D}', 524), ('\u{2022}', 524), ('\u{2026}', 734),
];

/// Trebuchet MS Bold (also bold italic), from PowerPoint's PDF export.
#[rustfmt::skip]
const TREBUCHET_BOLD: &[(char, u16)] = &[
    (' ', 301), ('$', 586), ('&', 706), ('(', 367), (')', 367), (',', 367), ('-', 367), ('.', 367), ('/', 390), ('0', 586),
    ('1', 586), ('2', 586), ('3', 586), ('4', 586), ('5', 586), ('6', 586), ('7', 586), ('8', 586), ('9', 586), (':', 367),
    ('?', 438), ('A', 633), ('B', 595), ('C', 612), ('D', 643), ('E', 569), ('F', 583), ('G', 671), ('H', 684), ('I', 278),
    ('J', 533), ('K', 617), ('L', 553), ('M', 745), ('N', 667), ('O', 703), ('P', 587), ('Q', 709), ('R', 611), ('S', 511),
    ('T', 612), ('U', 678), ('V', 622), ('W', 884), ('X', 601), ('Y', 613), ('a', 533), ('b', 582), ('c', 512), ('d', 581),
    ('e', 575), ('f', 370), ('g', 502), ('h', 593), ('i', 298), ('k', 548), ('l', 295), ('m', 859), ('n', 590), ('o', 566),
    ('p', 583), ('q', 584), ('r', 427), ('s', 431), ('t', 396), ('u', 591), ('v', 527), ('w', 784), ('x', 552), ('y', 534),
    ('z', 528), ('Ø', 684), ('\u{2019}', 367),
];

/// Trebuchet MS Italic, from PowerPoint's PDF export.
#[rustfmt::skip]
const TREBUCHET_ITALIC: &[(char, u16)] = &[
    (' ', 301), ('-', 367), ('.', 367), ('/', 524), ('2', 524), ('5', 524), ('8', 524), ('C', 598), ('E', 536), ('G', 676),
    ('N', 638), ('O', 674), ('P', 543), ('S', 481), ('T', 581), ('U', 648), ('W', 852), ('a', 525), ('b', 557), ('c', 460),
    ('d', 557), ('e', 537), ('f', 401), ('g', 502), ('h', 557), ('i', 307), ('j', 367), ('k', 504), ('l', 320), ('m', 830),
    ('n', 546), ('o', 537), ('p', 557), ('r', 417), ('s', 405), ('t', 420), ('u', 557), ('v', 490), ('w', 744), ('x', 501),
    ('y', 493),
];

/// Arial Rounded MT Bold (every style), from PowerPoint's PDF export.
#[rustfmt::skip]
const ARIAL_ROUNDED_BOLD: &[(char, u16)] = &[
    (' ', 250), ('!', 333), ('"', 479), ('#', 552), ('$', 594), ('%', 854), ('&', 760), ('\'', 240), ('(', 354), (')', 354), ('*', 438),
    ('+', 583), (',', 313), ('-', 333), ('.', 313), ('/', 281), ('0', 594), ('1', 594), ('2', 594), ('3', 594), ('4', 594),
    ('5', 594), ('6', 594), ('7', 594), ('8', 594), ('9', 594), (':', 313), (';', 313), ('<', 583), ('=', 583), ('>', 583),
    ('?', 573), ('@', 979), ('A', 719), ('B', 719), ('C', 740), ('D', 740), ('E', 667), ('F', 604), ('G', 792), ('H', 760),
    ('I', 313), ('J', 573), ('K', 740), ('L', 604), ('M', 833), ('N', 760), ('O', 792), ('P', 667), ('Q', 792), ('R', 719),
    ('S', 667), ('T', 625), ('U', 760), ('V', 688), ('W', 938), ('X', 604), ('Y', 625), ('Z', 646), ('[', 354), ('\\', 281), (']', 354), ('_', 500),
    ('a', 594), ('b', 625), ('c', 594), ('d', 625), ('e', 594), ('f', 333), ('g', 625), ('h', 604), ('i', 271), ('j', 271),
    ('k', 573), ('l', 271), ('m', 885), ('n', 604), ('o', 604), ('p', 625), ('q', 625), ('r', 438), ('s', 542), ('t', 354),
    ('u', 604), ('v', 542), ('w', 813), ('x', 521), ('y', 542), ('z', 521), ('{', 385), ('|', 281), ('}', 385), ('~', 583),
    ('±', 583), ('½', 854), ('\u{00e6}', 927), ('\u{00e9}', 594), ('\u{00f8}', 604), ('\u{2013}', 500), ('\u{2018}', 313),
    ('\u{2019}', 313), ('\u{201c}', 458), ('\u{201d}', 458), ('\u{2022}', 354),
];

/// Palatino Linotype, from PowerPoint's PDF export.
#[rustfmt::skip]
const PALATINO_REGULAR: &[(char, u16)] = &[
    (' ', 250), ('!', 278), ('"', 371), ('%', 840), ('&', 778), ('\'', 208), ('(', 333), (')', 333), ('*', 389), ('+', 500),
    (',', 250), ('-', 333), ('.', 250), ('/', 320), ('0', 500), ('1', 500), ('2', 500), ('3', 500), ('4', 500), ('5', 500),
    ('6', 500), ('7', 500), ('8', 500), ('9', 500), (':', 250), (';', 250), ('<', 500), ('=', 500), ('>', 500), ('?', 444),
    ('@', 683), ('A', 778), ('B', 611), ('C', 709), ('D', 774), ('E', 611), ('F', 556), ('G', 763), ('H', 832), ('I', 337),
    ('J', 333), ('K', 726), ('L', 611), ('M', 946), ('N', 831), ('O', 786), ('P', 604), ('Q', 786), ('R', 668), ('S', 525),
    ('T', 613), ('U', 778), ('V', 722), ('W', 1000), ('X', 667), ('Z', 667), ('[', 333), (']', 333), ('_', 500), ('a', 500),
    ('b', 553), ('c', 444), ('d', 611), ('e', 479), ('f', 333), ('g', 556), ('h', 582), ('i', 291), ('j', 234), ('k', 556),
    ('l', 291), ('m', 883), ('n', 582), ('o', 546), ('p', 601), ('q', 560), ('r', 395), ('s', 424), ('t', 326), ('u', 603),
    ('v', 565), ('w', 834), ('x', 516), ('y', 556), ('z', 500), ('|', 500), ('~', 500), ('\u{2013}', 500), ('\u{2019}', 278), ('\u{201C}', 500),
    ('\u{201D}', 500), ('\u{2022}', 606),
];

/// Palatino Linotype Bold, from PowerPoint's PDF export.
#[rustfmt::skip]
const PALATINO_BOLD: &[(char, u16)] = &[
    (' ', 250), ('!', 278), ('%', 889), ('&', 833), ('(', 333), (')', 333), ('+', 500), (',', 250), ('-', 333), ('.', 250),
    ('/', 296), ('0', 500), ('1', 500), ('2', 500), ('3', 500), ('4', 500), ('5', 500), ('6', 500), ('7', 500), ('9', 500),
    (':', 250), ('<', 500), ('=', 500), ('>', 500), ('?', 444), ('@', 697), ('A', 778), ('B', 661), ('C', 722), ('D', 831),
    ('E', 606), ('F', 558), ('G', 833), ('H', 833), ('I', 389), ('J', 389), ('K', 770), ('L', 606), ('M', 1000), ('N', 833),
    ('O', 833), ('P', 610), ('R', 714), ('S', 611), ('T', 667), ('U', 778), ('V', 778), ('W', 1000), ('Y', 667), ('Z', 667),
    ('a', 500), ('b', 611), ('c', 444), ('d', 611), ('e', 500), ('f', 389), ('g', 556), ('h', 611), ('i', 333), ('j', 333),
    ('k', 611), ('l', 333), ('m', 889), ('n', 611), ('o', 556), ('p', 611), ('q', 611), ('r', 389), ('s', 444), ('t', 333),
    ('u', 611), ('v', 556), ('w', 833), ('x', 500), ('y', 556), ('×', 500), ('\u{03BC}', 675),
];

/// Palatino Linotype Italic, from PowerPoint's PDF export.
#[rustfmt::skip]
const PALATINO_ITALIC: &[(char, u16)] = &[
    (' ', 250), ('!', 333), ('$', 500), ('%', 889), ('&', 778), ('(', 333), (')', 333), (',', 250), ('-', 333), ('.', 250),
    ('/', 296), ('0', 500), ('1', 500), ('2', 500), ('3', 500), ('4', 500), ('5', 500), ('6', 500), ('7', 500), ('8', 500),
    ('9', 500), (':', 250), (';', 250), ('<', 500), ('=', 500), ('>', 500), ('A', 722), ('B', 611), ('C', 667), ('D', 778),
    ('E', 611), ('F', 556), ('G', 722), ('H', 778), ('I', 333), ('J', 333), ('K', 667), ('L', 556), ('M', 944), ('N', 778),
    ('O', 778), ('P', 611), ('R', 667), ('S', 556), ('T', 611), ('U', 778), ('V', 658), ('W', 944), ('X', 722), ('Y', 667),
    ('Z', 667), ('a', 444), ('b', 463), ('c', 407), ('d', 500), ('e', 389), ('f', 278), ('g', 500), ('h', 500), ('i', 278),
    ('j', 278), ('k', 444), ('l', 278), ('m', 778), ('n', 556), ('o', 444), ('p', 500), ('q', 463), ('r', 389), ('s', 389),
    ('t', 333), ('u', 556), ('v', 500), ('w', 722), ('x', 500), ('y', 500), ('z', 444), ('~', 500), ('\u{2019}', 278), ('\u{201C}', 500),
    ('\u{201D}', 500),
];

/// Palatino Linotype Bold Italic, from PowerPoint's PDF export.
#[rustfmt::skip]
const PALATINO_BOLD_ITALIC: &[(char, u16)] = &[
    (' ', 250), ('-', 389), ('B', 667), ('M', 944), ('a', 556), ('b', 537), ('c', 444), ('d', 556), ('e', 444), ('f', 333),
    ('g', 500), ('h', 556), ('i', 333), ('l', 333), ('m', 833), ('n', 556), ('o', 556), ('p', 556), ('q', 537), ('r', 389),
    ('s', 444), ('t', 389), ('u', 556), ('v', 556), ('w', 833), ('y', 556),
];

/// Bookman Old Style, from PowerPoint's PDF export.
#[rustfmt::skip]
const BOOKMAN_REGULAR: &[(char, u16)] = &[
    (' ', 320), ('$', 620), ('\'', 220), ('(', 300), (')', 300), (',', 320), ('-', 400), ('.', 320), ('/', 600), ('0', 620),
    ('1', 620), ('2', 620), ('3', 620), ('4', 620), ('5', 620), ('6', 620), ('7', 620), ('8', 620), ('9', 620), (':', 320),
    ('<', 600), ('>', 600), ('?', 540), ('A', 680), ('B', 740), ('C', 740), ('D', 800), ('E', 720), ('F', 640), ('G', 800),
    ('H', 800), ('I', 340), ('J', 600), ('K', 720), ('L', 600), ('M', 920), ('N', 740), ('P', 620), ('R', 720), ('S', 660),
    ('T', 620), ('U', 780), ('V', 700), ('W', 960), ('Y', 640), ('Z', 640), ('_', 500), ('a', 580), ('b', 620), ('c', 520),
    ('d', 620), ('e', 520), ('f', 320), ('g', 540), ('h', 660), ('i', 300), ('j', 300), ('k', 620), ('l', 300), ('m', 940),
    ('n', 660), ('o', 560), ('p', 620), ('r', 440), ('s', 520), ('t', 380), ('u', 680), ('v', 520), ('w', 780), ('x', 560),
    ('y', 540), ('|', 600), ('\u{2013}', 500), ('\u{2019}', 220), ('\u{2022}', 460),
];

/// Bookman Old Style Bold, from PowerPoint's PDF export.
#[rustfmt::skip]
const BOOKMAN_BOLD: &[(char, u16)] = &[
    (' ', 340), ('+', 600), (',', 340), ('-', 360), ('.', 340), ('0', 660), ('1', 660), ('2', 660), ('3', 660), ('5', 660),
    ('6', 660), ('8', 660), ('9', 660), (':', 340), ('<', 600), ('>', 600), ('?', 660), ('A', 720), ('C', 740), ('D', 780),
    ('E', 720), ('F', 680), ('G', 780), ('H', 820), ('I', 400), ('J', 640), ('L', 640), ('M', 940), ('N', 740), ('O', 800),
    ('P', 660), ('Q', 800), ('R', 780), ('S', 660), ('T', 700), ('U', 740), ('W', 940), ('Y', 700), ('a', 580), ('b', 600),
    ('c', 580), ('d', 640), ('e', 580), ('f', 380), ('g', 580), ('h', 680), ('i', 360), ('j', 340), ('k', 660), ('l', 340),
    ('m', 1000), ('n', 680), ('o', 620), ('p', 640), ('q', 620), ('r', 460), ('s', 520), ('t', 460), ('u', 660), ('v', 600),
    ('w', 800), ('x', 600), ('y', 620), ('z', 560), ('~', 600), ('\u{2013}', 500), ('\u{2019}', 320), ('\u{201C}', 540), ('\u{201D}', 540),
];

/// Bookman Old Style Italic, from PowerPoint's PDF export.
#[rustfmt::skip]
const BOOKMAN_ITALIC: &[(char, u16)] = &[
    ('a', 620), ('b', 600), ('c', 480), ('e', 540), ('g', 560), ('h', 620), ('i', 280), ('k', 600), ('l', 280), ('n', 620),
    ('o', 540), ('p', 600), ('r', 400), ('s', 540), ('t', 340), ('v', 540), ('y', 600),
];

/// Bookman Old Style Bold Italic, from PowerPoint's PDF export.
#[rustfmt::skip]
const BOOKMAN_BOLD_ITALIC: &[(char, u16)] = &[
    (' ', 340), ('"', 380), ('(', 260), (')', 260), (',', 340), ('-', 280), ('0', 680), ('3', 680), ('4', 680), ('8', 680),
    ('9', 680), ('>', 620), ('A', 720), ('B', 720), ('C', 700), ('F', 660), ('L', 640), ('M', 860), ('N', 740), ('P', 640),
    ('Q', 760), ('R', 740), ('S', 700), ('a', 680), ('b', 600), ('c', 560), ('d', 680), ('e', 560), ('f', 420), ('h', 700),
    ('i', 380), ('k', 700), ('l', 380), ('m', 960), ('n', 680), ('o', 600), ('p', 660), ('r', 500), ('s', 540), ('t', 440),
    ('u', 680), ('v', 540), ('w', 860), ('y', 600),
];

/// Monotype Corsiva (every style), from PowerPoint's PDF export.
#[rustfmt::skip]
const MONOTYPE_CORSIVA: &[(char, u16)] = &[
    (' ', 220), ('$', 440), ('\'', 160), ('(', 260), (')', 220), ('*', 420), ('+', 520), (',', 220), ('-', 280), ('.', 220),
    ('/', 340), ('0', 440), ('1', 440), ('2', 440), ('3', 440), ('4', 440), ('5', 440), ('6', 440), ('7', 440), ('8', 440),
    ('9', 440), (':', 260), ('=', 520), ('@', 700), ('A', 620), ('B', 600), ('C', 520), ('D', 700), ('E', 620), ('F', 580),
    ('G', 620), ('H', 680), ('I', 380), ('J', 400), ('K', 660), ('L', 580), ('M', 840), ('N', 700), ('O', 600), ('P', 540),
    ('Q', 600), ('R', 600), ('S', 460), ('T', 500), ('U', 740), ('V', 640), ('W', 880), ('Y', 560), ('a', 420), ('b', 420),
    ('c', 340), ('d', 440), ('e', 340), ('f', 320), ('g', 400), ('h', 440), ('i', 240), ('k', 440), ('l', 240), ('m', 620),
    ('n', 460), ('o', 400), ('p', 440), ('r', 300), ('s', 320), ('t', 320), ('u', 460), ('v', 440), ('w', 680), ('x', 420),
    ('y', 400), ('z', 440), ('\u{03C1}', 445), ('\u{2013}', 500), ('\u{2018}', 240), ('\u{2019}', 240), ('\u{221A}', 549),
];

/// Microsoft Sans Serif (every style), from PowerPoint's PDF export.
#[rustfmt::skip]
const MICROSOFT_SANS_SERIF: &[(char, u16)] = &[
    (' ', 266), ('$', 556), ('(', 333), (')', 333), ('+', 584), (',', 278), ('-', 333), ('.', 278), ('0', 556), ('1', 556),
    ('2', 556), ('3', 556), ('4', 556), ('5', 556), ('6', 556), ('7', 556), ('8', 556), ('9', 556), (':', 278), ('=', 584),
    ('A', 667), ('B', 667), ('C', 722), ('D', 722), ('E', 667), ('F', 611), ('G', 778), ('H', 722), ('K', 667), ('L', 556),
    ('M', 833), ('N', 722), ('O', 778), ('P', 667), ('R', 722), ('S', 667), ('T', 611), ('U', 722), ('V', 667), ('W', 944),
    ('a', 556), ('b', 556), ('c', 500), ('d', 556), ('e', 556), ('f', 278), ('g', 556), ('h', 556), ('i', 228), ('k', 500),
    ('l', 228), ('m', 833), ('n', 556), ('o', 556), ('p', 556), ('q', 556), ('r', 333), ('s', 500), ('t', 278), ('u', 556),
    ('v', 500), ('w', 722), ('x', 500), ('y', 500), ('z', 500), ('\u{00A7}', 556), ('\u{2022}', 350),
];

/// Segoe UI, from PowerPoint's PDF export.
#[rustfmt::skip]
const SEGOE_UI_REGULAR: &[(char, u16)] = &[
    (' ', 274), ('(', 302), (')', 302), ('+', 684), (',', 217), ('-', 400), ('.', 217), ('/', 390), ('0', 539), ('1', 539),
    ('2', 539), ('5', 539), ('6', 539), ('9', 539), (':', 217), ('=', 684), ('A', 645), ('B', 573), ('C', 619), ('D', 701),
    ('E', 506), ('F', 488), ('G', 686), ('H', 710), ('I', 266), ('J', 357), ('L', 471), ('M', 898), ('N', 748), ('O', 754),
    ('P', 560), ('Q', 754), ('R', 598), ('S', 531), ('T', 524), ('U', 687), ('V', 621), ('W', 934), ('X', 590), ('_', 415),
    ('a', 509), ('b', 588), ('c', 462), ('d', 589), ('e', 523), ('f', 313), ('g', 589), ('h', 566), ('i', 242), ('j', 242),
    ('k', 497), ('l', 242), ('m', 861), ('n', 566), ('o', 586), ('p', 588), ('q', 589), ('r', 348), ('s', 424), ('t', 339),
    ('u', 566), ('v', 479), ('w', 723), ('x', 459), ('y', 484), ('z', 452), ('\u{00B0}', 377), ('á', 509), ('\u{2013}', 500), ('\u{2026}', 733),
    ('\u{2248}', 685),
];

/// Segoe UI Bold, from PowerPoint's PDF export.
#[rustfmt::skip]
const SEGOE_UI_BOLD: &[(char, u16)] = &[
    (' ', 276), ('(', 369), (')', 369), ('+', 707), (',', 271), ('-', 404), ('.', 271), ('/', 443), ('0', 575), ('1', 575),
    ('2', 575), ('3', 575), ('4', 575), ('6', 575), ('7', 575), ('8', 575), (':', 271), ('=', 707), ('@', 954), ('A', 703),
    ('B', 641), ('C', 624), ('D', 737), ('E', 532), ('F', 520), ('G', 711), ('H', 766), ('I', 317), ('J', 445), ('L', 511),
    ('M', 957), ('N', 790), ('O', 758), ('P', 614), ('R', 653), ('S', 561), ('T', 586), ('U', 723), ('V', 667), ('W', 1005),
    ('X', 655), ('a', 538), ('b', 620), ('c', 480), ('d', 619), ('e', 541), ('f', 383), ('g', 619), ('h', 602), ('i', 284),
    ('j', 284), ('l', 284), ('m', 916), ('n', 605), ('o', 611), ('p', 620), ('r', 398), ('s', 440), ('t', 389), ('u', 605),
    ('v', 542), ('w', 797), ('x', 552), ('y', 538), ('\u{2013}', 500), ('\u{201C}', 493), ('\u{201D}', 493),
];

/// Segoe UI Italic, from PowerPoint's PDF export.
#[rustfmt::skip]
const SEGOE_UI_ITALIC: &[(char, u16)] = &[
    ('C', 639), ('c', 436), ('e', 487), ('m', 858), ('n', 562), ('o', 535), ('s', 395), ('t', 323), ('u', 558),
];

/// Segoe UI Bold Italic, from PowerPoint's PDF export.
#[rustfmt::skip]
const SEGOE_UI_BOLD_ITALIC: &[(char, u16)] = &[
    (' ', 275), ('-', 404), ('0', 576), ('2', 576), ('?', 449), ('A', 703), ('C', 635), ('D', 753), ('E', 530), ('F', 521),
    ('G', 709), ('J', 443), ('L', 512), ('M', 870), ('O', 759), ('P', 630), ('Q', 759), ('R', 640), ('S', 537), ('V', 667),
    ('W', 1008), ('X', 655), ('a', 593), ('b', 593), ('c', 462), ('d', 593), ('e', 520), ('f', 375), ('g', 593), ('h', 598),
    ('i', 317), ('j', 263), ('k', 562), ('l', 317), ('m', 911), ('n', 598), ('o', 575), ('p', 593), ('q', 593), ('r', 400),
    ('s', 439), ('t', 375), ('u', 598), ('v', 533), ('y', 538),
];

/// Lucida Sans, from PowerPoint's PDF export.
#[rustfmt::skip]
const LUCIDA_SANS_REGULAR: &[(char, u16)] = &[
    (' ', 316), ('$', 632), ('%', 668), ('\'', 229), ('(', 325), (')', 325), (',', 316), ('-', 325), ('.', 316), ('/', 494),
    ('0', 632), ('1', 632), ('2', 632), ('3', 632), ('4', 632), ('5', 632), ('6', 632), ('7', 632), ('8', 632), ('9', 632),
    (':', 316), (';', 316), ('>', 632), ('?', 422), ('A', 690), ('B', 575), ('C', 692), ('D', 749), ('E', 542), ('F', 536),
    ('G', 723), ('H', 735), ('I', 288), ('J', 311), ('L', 533), ('M', 861), ('N', 739), ('O', 777), ('P', 553), ('Q', 777),
    ('R', 632), ('S', 539), ('T', 632), ('U', 693), ('W', 855), ('X', 626), ('Y', 623), ('[', 325), (']', 325), ('a', 552),
    ('b', 629), ('c', 512), ('d', 629), ('e', 557), ('f', 368), ('g', 624), ('h', 621), ('i', 289), ('j', 304), ('k', 584),
    ('l', 289), ('m', 934), ('n', 621), ('o', 614), ('p', 629), ('q', 629), ('r', 409), ('s', 510), ('t', 374), ('u', 621),
    ('v', 518), ('w', 771), ('x', 613), ('y', 522), ('z', 573), ('½', 801), ('\u{2013}', 500), ('\u{2018}', 316), ('\u{2019}', 316), ('\u{201C}', 374),
    ('\u{201D}', 374), ('\u{2022}', 632),
];

/// Lucida Sans Demibold (bold), from PowerPoint's PDF export.
#[rustfmt::skip]
const LUCIDA_SANS_DEMI: &[(char, u16)] = &[
    (' ', 319), (',', 247), ('-', 301), ('1', 639), (':', 247), ('?', 497), ('A', 736), ('B', 630), ('C', 712), ('D', 793),
    ('E', 601), ('F', 574), ('G', 746), ('H', 780), ('I', 332), ('J', 418), ('L', 582), ('M', 908), ('N', 769), ('O', 823),
    ('P', 613), ('R', 690), ('S', 571), ('T', 690), ('U', 736), ('V', 699), ('W', 904), ('Y', 687), ('a', 588), ('b', 663),
    ('c', 532), ('d', 663), ('e', 586), ('f', 415), ('g', 660), ('h', 657), ('i', 325), ('j', 333), ('k', 633), ('l', 325),
    ('m', 970), ('n', 657), ('o', 639), ('p', 663), ('r', 455), ('s', 565), ('t', 405), ('u', 657), ('v', 593), ('x', 591),
    ('y', 583), ('z', 591), ('\u{2013}', 500), ('\u{2019}', 247), ('\u{201C}', 452), ('\u{201D}', 452),
];

/// Lucida Sans Italic, from PowerPoint's PDF export.
#[rustfmt::skip]
const LUCIDA_SANS_ITALIC: &[(char, u16)] = &[
    ('(', 325), (',', 316), ('M', 828), ('P', 575), ('R', 632), ('X', 621), ('Y', 608), ('a', 608), ('c', 503), ('e', 529),
    ('g', 608), ('h', 621), ('i', 289), ('l', 289), ('n', 621), ('o', 566), ('p', 608), ('r', 478), ('s', 489), ('t', 383),
    ('x', 543),
];

/// Lucida Sans Demibold Italic (bold italic), from PowerPoint's PDF export.
#[rustfmt::skip]
const LUCIDA_SANS_DEMI_ITALIC: &[(char, u16)] = &[
    (' ', 330), (',', 332), ('A', 735), ('C', 711), ('F', 582), ('G', 732), ('J', 458), ('K', 699), ('L', 587), ('M', 892),
    ('N', 762), ('O', 819), ('P', 614), ('R', 675), ('S', 603), ('T', 693), ('W', 945), ('a', 642), ('c', 523), ('d', 645),
    ('e', 570), ('f', 425), ('g', 645), ('h', 650), ('i', 316), ('k', 622), ('l', 316), ('m', 966), ('n', 650), ('o', 614),
    ('p', 645), ('r', 512), ('s', 506), ('t', 410), ('u', 647), ('v', 586), ('w', 827), ('y', 592), ('z', 584),
];

/// Lucida Sans Unicode (every style), from PowerPoint's PDF export.
#[rustfmt::skip]
const LUCIDA_SANS_UNICODE: &[(char, u16)] = &[
    (' ', 316), ('"', 374), ('%', 668), ('&', 697), ('\'', 229), ('(', 325), (')', 325), ('*', 482), ('+', 795), (',', 316),
    ('-', 579), ('.', 316), ('/', 524), ('0', 632), ('1', 632), ('2', 632), ('3', 632), ('4', 632), ('5', 632), ('6', 632),
    ('7', 632), ('8', 632), ('9', 632), (':', 316), (';', 316), ('<', 795), ('=', 795), ('>', 795), ('?', 422), ('A', 690),
    ('B', 575), ('C', 692), ('D', 749), ('E', 542), ('F', 536), ('G', 723), ('H', 735), ('I', 288), ('J', 311), ('K', 653),
    ('L', 533), ('M', 861), ('N', 739), ('O', 777), ('P', 553), ('Q', 777), ('R', 632), ('S', 539), ('T', 632), ('U', 693),
    ('V', 654), ('W', 855), ('X', 626), ('Y', 623), ('Z', 604), ('^', 632), ('_', 500), ('a', 552), ('b', 629), ('c', 512),
    ('d', 629), ('e', 557), ('f', 368), ('g', 624), ('h', 621), ('i', 289), ('j', 304), ('k', 584), ('l', 289), ('m', 934),
    ('n', 621), ('o', 614), ('p', 629), ('q', 629), ('r', 409), ('s', 510), ('t', 374), ('u', 621), ('v', 518), ('w', 771),
    ('x', 613), ('y', 522), ('z', 573), ('{', 325), ('}', 325), ('~', 632), ('\u{00AE}', 632), ('\u{2013}', 500), ('\u{2019}', 316), ('\u{201C}', 374),
    ('\u{201D}', 374), ('\u{2022}', 632), ('\u{21D2}', 939), ('\u{220A}', 665),
];

/// Impact (every style), from PowerPoint's PDF export.
#[rustfmt::skip]
const IMPACT: &[(char, u16)] = &[
    (' ', 176), ('!', 270), ('#', 626), ('%', 693), ('&', 576), ('\'', 185), ('(', 313), (')', 313), (',', 168), ('-', 294),
    ('.', 185), ('/', 396), ('0', 536), ('1', 381), ('2', 502), ('3', 530), ('4', 500), ('5', 537), ('6', 542), ('7', 392),
    ('8', 535), ('9', 542), (':', 202), ('?', 525), ('A', 508), ('B', 552), ('C', 554), ('D', 553), ('E', 416), ('F', 398),
    ('G', 551), ('H', 555), ('I', 288), ('J', 331), ('K', 537), ('L', 380), ('M', 717), ('N', 542), ('O', 546), ('P', 502),
    ('Q', 546), ('R', 539), ('S', 517), ('T', 461), ('U', 547), ('V', 523), ('W', 814), ('X', 482), ('Y', 473), ('a', 504),
    ('b', 520), ('c', 495), ('d', 520), ('e', 511), ('f', 289), ('g', 519), ('h', 524), ('i', 274), ('j', 280), ('k', 478),
    ('l', 274), ('m', 771), ('n', 523), ('o', 511), ('p', 519), ('q', 518), ('r', 358), ('s', 471), ('t', 305), ('u', 522),
    ('v', 437), ('w', 669), ('x', 434), ('y', 448), ('z', 351), ('~', 525), ('\u{2013}', 500), ('\u{201C}', 345), ('\u{201D}', 345), ('\u{2022}', 348),
    ('\u{2026}', 553),
];

/// Franklin Gothic Medium (every style), from PowerPoint's PDF export.
#[rustfmt::skip]
const FRANKLIN_GOTHIC_MEDIUM: &[(char, u16)] = &[
    (' ', 250), ('(', 293), (')', 293), (',', 241), ('-', 241), ('.', 241), ('/', 479), ('0', 586), ('1', 586), ('2', 586),
    ('3', 586), ('4', 586), ('5', 586), ('6', 586), ('7', 586), ('8', 586), ('9', 586), (':', 241), ('A', 603), ('B', 607),
    ('C', 579), ('D', 655), ('E', 537), ('F', 508), ('G', 642), ('H', 641), ('I', 267), ('J', 372), ('K', 614), ('L', 499),
    ('M', 801), ('N', 650), ('O', 644), ('P', 599), ('Q', 644), ('R', 643), ('S', 571), ('T', 483), ('U', 595), ('V', 541),
    ('W', 883), ('X', 566), ('Y', 543), ('a', 541), ('b', 539), ('c', 466), ('d', 539), ('e', 524), ('f', 316), ('g', 518),
    ('h', 542), ('i', 245), ('j', 245), ('k', 532), ('l', 245), ('m', 870), ('n', 542), ('o', 529), ('p', 539), ('q', 542),
    ('r', 332), ('s', 454), ('t', 322), ('u', 540), ('v', 444), ('w', 697), ('x', 441), ('y', 442), ('z', 418), ('\u{2013}', 586),
    ('\u{2019}', 241),
];

/// Calisto MT Regular, from PowerPoint's PDF export.
#[rustfmt::skip]
const CALISTO_REGULAR: &[(char, u16)] = &[
    (' ', 255), (',', 281), ('W', 1042), ('a', 490), ('b', 510), ('c', 448), ('d', 542), ('e', 458), ('f', 302), ('h', 552), ('i', 281), ('l', 271), ('m', 844), ('n', 552), ('o', 542), ('p', 531), ('r', 354), ('s', 385), ('t', 302), ('v', 500), ('y', 510),
];
/// Calisto MT Bold, from PowerPoint's PDF export.
#[rustfmt::skip]
const CALISTO_BOLD: &[(char, u16)] = &[
    (' ', 255), ('R', 729), ('a', 500), ('c', 448), ('e', 469),
];

/// Calibri Light (every style), from PowerPoint's PDF export.
#[rustfmt::skip]
const CALIBRI_LIGHT: &[(char, u16)] = &[
    (' ', 226),
    ('!', 326),
    (',', 245),
    ('-', 306),
    ('.', 245),
    ('/', 362),
    ('1', 507),
    ('2', 507),
    ('3', 507),
    ('5', 507),
    ('6', 507),
    ('7', 507),
    (':', 263),
    ('A', 563),
    ('B', 535),
    ('C', 535),
    ('D', 607),
    ('F', 460),
    ('G', 627),
    ('H', 619),
    ('I', 244),
    ('L', 419),
    ('M', 845),
    ('P', 508),
    ('R', 532),
    ('S', 453),
    ('T', 483),
    ('_', 498),
    ('a', 471),
    ('b', 520),
    ('c', 425),
    ('d', 520),
    ('e', 494),
    ('f', 299),
    ('g', 469),
    ('h', 520),
    ('i', 221),
    ('k', 441),
    ('l', 221),
    ('m', 791),
    ('n', 520),
    ('o', 521),
    ('p', 520),
    ('q', 520),
    ('r', 345),
    ('s', 387),
    ('t', 329),
    ('u', 520),
    ('v', 440),
    ('w', 699),
    ('x', 418),
    ('y', 441),
    ('ê', 494),
    ('\u{2026}', 679),
];

/// Cambria (also italic), from PowerPoint's PDF export.
#[rustfmt::skip]
const CAMBRIA_REGULAR: &[(char, u16)] = &[
    (' ', 220), ('%', 890), ('&', 688), ('(', 382), (')', 382), ('+', 554), (',', 205), ('-', 332), ('.', 205), ('/', 490),
    ('0', 554), ('1', 554), ('2', 554), ('3', 554), ('4', 554), ('5', 554), ('6', 554), ('7', 554), ('8', 554), ('9', 554),
    (':', 264), (';', 264), ('<', 554), ('=', 554), ('>', 554), ('?', 422), ('A', 623), ('B', 611), ('C', 563), ('D', 662),
    ('E', 575), ('F', 537), ('G', 611), ('H', 687), ('I', 324), ('J', 307), ('K', 629), ('L', 537), ('M', 815), ('N', 681),
    ('O', 653), ('P', 568), ('Q', 653), ('R', 621), ('S', 496), ('T', 593), ('U', 648), ('V', 604), ('W', 921), ('Y', 570),
    ('Z', 538), ('[', 350), (']', 350), ('^', 554), ('_', 371), ('a', 488), ('b', 547), ('c', 441), ('d', 555), ('e', 488),
    ('f', 303), ('g', 494), ('h', 552), ('i', 278), ('j', 266), ('k', 524), ('l', 271), ('m', 832), ('n', 558), ('o', 531),
    ('p', 556), ('q', 547), ('r', 414), ('s', 430), ('t', 338), ('u', 552), ('v', 504), ('w', 774), ('x', 483), ('y', 504),
    ('z', 455), ('~', 712), ('\u{03B3}', 507), ('\u{03B8}', 547), ('\u{03BC}', 546), ('\u{03BD}', 482), ('\u{03C0}', 602), ('\u{03C4}', 478), ('\u{2013}', 500), ('\u{2018}', 221),
    ('\u{2019}', 221), ('\u{2022}', 443),
];

/// Cambria Bold (also bold italic), from PowerPoint's PDF export.
#[rustfmt::skip]
const CAMBRIA_BOLD: &[(char, u16)] = &[
    (' ', 220), ('-', 337), ('.', 232), ('/', 505), ('0', 573), ('1', 592), ('2', 592), ('3', 592), ('4', 592), ('5', 592),
    ('6', 592), ('7', 573), ('9', 592), ('A', 652), ('B', 651), ('C', 573), ('D', 705), ('E', 578), ('F', 551), ('G', 646),
    ('H', 722), ('I', 350), ('K', 682), ('M', 818), ('O', 675), ('P', 614), ('R', 662), ('S', 513), ('T', 639), ('U', 676),
    ('V', 596), ('W', 930), ('Y', 604), ('a', 535), ('b', 591), ('c', 469), ('d', 597), ('e', 531), ('f', 326), ('g', 520),
    ('h', 597), ('i', 314), ('k', 592), ('l', 308), ('m', 890), ('n', 604), ('o', 569), ('p', 597), ('q', 591), ('r', 461),
    ('s', 459), ('t', 365), ('u', 597), ('v', 531), ('w', 798), ('x', 525), ('y', 531), ('z', 479),
];

/// Consolas (every style), from PowerPoint's PDF export.
#[rustfmt::skip]
const CONSOLAS: &[(char, u16)] = &[
    (' ', 550), ('(', 550), (')', 550), ('*', 550), ('+', 550), (',', 550), ('-', 550), ('.', 550), ('/', 550), ('0', 550),
    ('1', 550), ('2', 550), ('3', 550), ('4', 550), ('5', 550), ('6', 550), ('7', 550), ('8', 550), (':', 550), ('<', 550),
    ('=', 550), ('>', 550), ('A', 550), ('C', 550), ('D', 550), ('F', 550), ('I', 550), ('M', 550), ('N', 550), ('P', 550),
    ('S', 550), ('T', 550), ('U', 550), ('X', 550), ('[', 550), (']', 550), ('_', 550), ('a', 550), ('b', 550), ('c', 550),
    ('d', 550), ('e', 550), ('f', 550), ('g', 550), ('h', 550), ('i', 550), ('k', 550), ('l', 550), ('m', 550), ('n', 550),
    ('o', 550), ('p', 550), ('q', 550), ('r', 550), ('s', 550), ('t', 550), ('u', 550), ('v', 550), ('w', 550), ('x', 550),
    ('y', 550), ('{', 550), ('}', 550), ('\u{201C}', 550), ('\u{201D}', 550), ('\u{2026}', 550),
];

/// Gill Sans MT (also bold and bold italic), from PowerPoint's PDF export.
#[rustfmt::skip]
const GILL_SANS_MT_REGULAR: &[(char, u16)] = &[
    (' ', 278), ('%', 676), ('(', 323), (')', 323), (',', 219), ('-', 323), ('.', 219), ('0', 500), ('1', 500), ('2', 500),
    ('3', 500), ('4', 500), ('5', 500), ('6', 500), ('7', 500), ('9', 500), (':', 219), ('A', 667), ('C', 708), ('D', 750),
    ('E', 500), ('F', 469), ('G', 740), ('H', 729), ('I', 250), ('J', 250), ('K', 656), ('M', 781), ('N', 781), ('O', 823),
    ('P', 510), ('R', 604), ('S', 458), ('T', 604), ('U', 708), ('Z', 646), ('a', 427), ('b', 500), ('c', 438), ('d', 510),
    ('e', 479), ('f', 250), ('g', 427), ('h', 500), ('i', 219), ('k', 479), ('l', 219), ('m', 771), ('n', 500), ('o', 552),
    ('p', 500), ('q', 500), ('r', 396), ('s', 385), ('t', 333), ('u', 500), ('v', 438), ('w', 719), ('x', 500), ('y', 438),
    ('z', 417), ('\u{201C}', 427), ('\u{201D}', 427),
];

/// Gill Sans MT Italic, from PowerPoint's PDF export.
#[rustfmt::skip]
const GILL_SANS_MT_ITALIC: &[(char, u16)] = &[
    (':', 198), ('N', 688), ('S', 458), ('c', 385), ('e', 438), ('o', 448), ('r', 313), ('t', 281), ('u', 469),
];

/// Lucida Console (every style), from PowerPoint's PDF export.
#[rustfmt::skip]
const LUCIDA_CONSOLE: &[(char, u16)] = &[
    (' ', 603), ('!', 603), ('"', 603), ('(', 603), (')', 603), ('+', 603), (',', 603), ('-', 603), ('.', 603), ('/', 603),
    ('0', 603), ('1', 603), ('2', 603), ('3', 603), ('4', 603), ('5', 603), ('6', 603), ('7', 603), ('9', 603), (':', 603),
    (';', 603), ('<', 603), ('=', 603), ('@', 603), ('A', 603), ('B', 603), ('C', 603), ('D', 603), ('E', 603), ('F', 603),
    ('G', 603), ('H', 603), ('I', 603), ('J', 603), ('L', 603), ('M', 603), ('N', 603), ('O', 603), ('P', 603), ('R', 603),
    ('S', 603), ('T', 603), ('U', 603), ('V', 603), ('W', 603), ('X', 603), ('Y', 603), ('Z', 603), ('[', 603), (']', 603),
    ('_', 603), ('a', 603), ('b', 603), ('c', 603), ('d', 603), ('e', 603), ('f', 603), ('g', 603), ('h', 603), ('i', 603),
    ('j', 603), ('k', 603), ('l', 603), ('m', 603), ('n', 603), ('o', 603), ('p', 603), ('r', 603), ('s', 603), ('t', 603),
    ('u', 603), ('v', 603), ('w', 603), ('x', 603), ('y', 603), ('z', 603), ('{', 603), ('}', 603),
];

/// Tw Cen MT, from PowerPoint's PDF export.
#[rustfmt::skip]
const TW_CEN_MT_REGULAR: &[(char, u16)] = &[
    (' ', 276), ('!', 219), ('%', 833), ('&', 667), ('(', 271), (')', 271), ('*', 438), (',', 219), ('-', 333), ('.', 219),
    ('/', 500), ('0', 552), ('1', 552), ('2', 552), ('3', 552), ('4', 552), ('5', 552), ('7', 552), ('8', 552), (':', 219),
    (';', 271), ('=', 667), ('?', 385), ('@', 1015), ('A', 604), ('B', 500), ('C', 604), ('D', 604), ('E', 438), ('F', 438),
    ('G', 771), ('I', 219), ('K', 552), ('L', 385), ('M', 771), ('N', 667), ('O', 771), ('P', 500), ('Q', 771), ('R', 500),
    ('S', 500), ('T', 438), ('U', 604), ('V', 604), ('W', 1000), ('[', 271), ('\\', 500), (']', 271), ('_', 500), ('a', 552),
    ('b', 552), ('c', 385), ('d', 552), ('e', 500), ('f', 333), ('g', 552), ('h', 438), ('i', 219), ('j', 219), ('k', 438),
    ('l', 219), ('m', 667), ('n', 438), ('o', 500), ('p', 552), ('q', 552), ('r', 333), ('s', 333), ('t', 271), ('u', 438),
    ('v', 438), ('w', 667), ('x', 500), ('y', 500), ('{', 334), ('}', 334), ('\u{2013}', 500), ('\u{2019}', 219), ('\u{201C}', 385), ('\u{201D}', 385),
    ('\u{2022}', 350),
];

/// Tw Cen MT Bold (also bold italic), from PowerPoint's PDF export.
#[rustfmt::skip]
const TW_CEN_MT_BOLD: &[(char, u16)] = &[
    ('D', 635), ('e', 479), ('f', 313), ('i', 260), ('n', 531), ('o', 531), ('t', 260),
];

/// Tw Cen MT Italic, from PowerPoint's PDF export.
#[rustfmt::skip]
const TW_CEN_MT_ITALIC: &[(char, u16)] = &[
    (' ', 276), ('(', 333), (')', 333), ('W', 1000), ('a', 500), ('d', 500), ('e', 438), ('f', 333), ('i', 219), ('k', 438),
    ('m', 666), ('o', 500), ('p', 500), ('r', 333),
];

/// Berlin Sans FB, from PowerPoint's PDF export.
#[rustfmt::skip]
const BERLIN_SANS_FB_REGULAR: &[(char, u16)] = &[
    (' ', 250), ('%', 736), ('&', 688), ('(', 351), (')', 351), ('+', 404), (',', 215), ('-', 386), ('.', 215), ('/', 286),
    ('0', 597), ('1', 280), ('2', 485), ('3', 471), ('4', 500), ('5', 476), ('6', 513), ('7', 441), ('8', 458), ('9', 513),
    (':', 200), ('=', 436), ('@', 621), ('A', 659), ('B', 611), ('C', 593), ('D', 680), ('E', 538), ('F', 533), ('G', 675),
    ('H', 716), ('I', 237), ('J', 267), ('K', 596), ('L', 517), ('M', 790), ('N', 718), ('O', 725), ('P', 624), ('Q', 725),
    ('R', 594), ('S', 467), ('T', 513), ('U', 660), ('V', 619), ('W', 892), ('Z', 505), ('a', 554), ('b', 554), ('c', 402),
    ('d', 556), ('e', 482), ('f', 294), ('g', 520), ('h', 520), ('i', 220), ('j', 221), ('k', 547), ('l', 220), ('m', 839),
    ('n', 523), ('o', 511), ('p', 564), ('q', 560), ('r', 333), ('s', 299), ('t', 342), ('u', 552), ('v', 506), ('w', 729),
    ('x', 434), ('y', 476), ('z', 421), ('~', 487), ('é', 482), ('í', 220), ('ü', 552), ('\u{2013}', 565), ('\u{2026}', 645),
];

/// Berlin Sans FB Bold, from PowerPoint's PDF export.
#[rustfmt::skip]
const BERLIN_SANS_FB_BOLD: &[(char, u16)] = &[
    (' ', 250), ('/', 375), ('1', 384), ('2', 548), ('5', 533), ('=', 527), ('A', 729), ('B', 699), ('C', 652), ('E', 591),
    ('F', 590), ('H', 773), ('I', 358), ('L', 576), ('M', 848), ('N', 770), ('O', 776), ('P', 679), ('R', 679), ('S', 477),
    ('T', 543), ('V', 686), ('a', 623), ('b', 624), ('c', 431), ('d', 624), ('e', 540), ('f', 394), ('g', 612), ('h', 610),
    ('i', 328), ('l', 328), ('m', 906), ('n', 610), ('o', 546), ('p', 640), ('q', 623), ('r', 422), ('s', 374), ('t', 421),
    ('u', 614), ('v', 566), ('w', 803), ('y', 584),
];

/// Tempus Sans ITC, from PowerPoint's PDF export.
#[rustfmt::skip]
const TEMPUS_SANS_ITC: &[(char, u16)] = &[
    (' ', 255), ('$', 408), ('&', 739), ('(', 430), (')', 430), (',', 250), ('-', 476), ('.', 250), ('/', 481), ('0', 664),
    ('2', 561), ('3', 485), ('4', 570), ('5', 501), ('6', 495), ('7', 506), ('9', 508), (':', 250), (';', 250), ('>', 300),
    ('?', 336), ('A', 753), ('B', 534), ('C', 622), ('D', 657), ('E', 543), ('F', 525), ('G', 698), ('H', 770), ('I', 300),
    ('K', 657), ('L', 494), ('M', 895), ('N', 818), ('O', 776), ('P', 552), ('R', 611), ('S', 415), ('T', 537), ('U', 731),
    ('V', 657), ('W', 997), ('Y', 570), ('Z', 627), ('a', 436), ('b', 531), ('c', 425), ('d', 522), ('e', 457), ('f', 312),
    ('g', 508), ('h', 544), ('i', 257), ('j', 257), ('k', 508), ('l', 257), ('m', 865), ('n', 568), ('o', 585), ('p', 500),
    ('r', 343), ('s', 342), ('t', 351), ('u', 561), ('v', 456), ('w', 663), ('x', 454), ('y', 503), ('z', 430), ('\u{2013}', 571),
    ('\u{201C}', 389), ('\u{201D}', 389), ('\u{2022}', 500),
];

/// Footlight MT Light, from PowerPoint's PDF export.
#[rustfmt::skip]
const FOOTLIGHT_MT_LIGHT: &[(char, u16)] = &[
    (' ', 250), (',', 240), ('-', 406), ('.', 240), ('/', 510), ('0', 552), ('1', 552), ('2', 552), ('3', 552), ('5', 552),
    ('6', 552), ('7', 552), ('8', 552), ('9', 552), (':', 240), ('?', 448), ('A', 604), ('B', 542), ('C', 615), ('D', 708),
    ('E', 479), ('F', 427), ('G', 667), ('H', 688), ('I', 302), ('J', 292), ('K', 583), ('L', 469), ('M', 885), ('N', 677),
    ('O', 729), ('P', 479), ('R', 542), ('S', 448), ('T', 521), ('U', 677), ('W', 969), ('_', 500), ('a', 469), ('b', 510),
    ('c', 448), ('d', 521), ('e', 438), ('f', 313), ('g', 500), ('h', 552), ('i', 271), ('k', 500), ('l', 271), ('m', 802),
    ('n', 552), ('o', 490), ('p', 531), ('r', 396), ('s', 365), ('t', 292), ('u', 552), ('v', 479), ('w', 750), ('x', 521),
    ('y', 469), ('\u{2013}', 500), ('\u{2019}', 240), ('\u{201C}', 458), ('\u{201D}', 458),
];

/// Lucida Handwriting, from PowerPoint's PDF export.
#[rustfmt::skip]
const LUCIDA_HANDWRITING: &[(char, u16)] = &[
    (' ', 337), ('(', 649), (')', 535), ('*', 485), (',', 349), ('-', 481), ('1', 675), ('2', 675), (':', 329), ('?', 554),
    ('A', 762), ('B', 754), ('C', 708), ('D', 866), ('E', 620), ('F', 613), ('H', 865), ('I', 545), ('K', 738), ('L', 611),
    ('M', 937), ('O', 864), ('P', 687), ('Q', 862), ('S', 560), ('T', 664), ('U', 851), ('V', 670), ('W', 948), ('X', 685),
    ('a', 792), ('b', 657), ('c', 571), ('d', 789), ('e', 585), ('f', 361), ('g', 714), ('h', 750), ('i', 443), ('k', 648),
    ('l', 406), ('m', 1075), ('n', 807), ('o', 670), ('p', 611), ('q', 636), ('r', 541), ('s', 429), ('t', 439), ('u', 781),
    ('v', 564), ('w', 837), ('x', 643), ('y', 575), ('z', 622), ('|', 301),
];

/// Felix Titling, from PowerPoint's PDF export.
#[rustfmt::skip]
const FELIX_TITLING: &[(char, u16)] = &[
    (' ', 291), ('!', 167), ('(', 365), (')', 365), (',', 167), ('-', 250), ('.', 167), ('/', 281), ('0', 582), (':', 167),
    (';', 167), ('?', 354), ('A', 688), ('B', 583), ('C', 771), ('D', 844), ('E', 542), ('G', 760), ('H', 740), ('I', 260),
    ('K', 823), ('L', 542), ('M', 885), ('N', 802), ('O', 813), ('P', 531), ('R', 792), ('S', 479), ('T', 604), ('U', 750),
    ('W', 1031), ('a', 688), ('b', 583), ('c', 771), ('d', 844), ('e', 542), ('f', 500), ('g', 760), ('h', 740), ('i', 260),
    ('j', 260), ('k', 823), ('l', 542), ('m', 885), ('n', 802), ('o', 813), ('p', 531), ('q', 813), ('r', 792), ('s', 479),
    ('t', 604), ('u', 750), ('v', 688), ('w', 1031), ('x', 677), ('y', 573), ('z', 708), ('~', 531), ('\u{2013}', 500), ('\u{2019}', 167),
    ('\u{201C}', 333), ('\u{201D}', 333), ('\u{2022}', 350),
];

/// Century Schoolbook, from PowerPoint's PDF export.
#[rustfmt::skip]
const CENTURY_SCHOOLBOOK_REGULAR: &[(char, u16)] = &[
    (' ', 278), (',', 278), ('.', 278), ('0', 556), ('1', 556), ('2', 556), ('3', 556), ('5', 556), ('=', 606), ('A', 722),
    ('C', 722), ('D', 778), ('H', 833), ('J', 556), ('O', 778), ('P', 667), ('R', 722), ('S', 630), ('T', 667), ('a', 556),
    ('c', 444), ('d', 574), ('e', 500), ('f', 333), ('g', 537), ('h', 611), ('i', 315), ('l', 315), ('m', 889), ('n', 611),
    ('o', 500), ('p', 574), ('r', 444), ('s', 463), ('t', 389), ('u', 611), ('y', 537), ('z', 481), ('\u{2013}', 556), ('\u{2022}', 606),
];

/// Century Schoolbook Bold, from PowerPoint's PDF export.
#[rustfmt::skip]
const CENTURY_SCHOOLBOOK_BOLD: &[(char, u16)] = &[
    (' ', 287), ('&', 852), ('(', 389), (')', 389), (',', 278), ('-', 333), ('.', 278), ('/', 278), ('2', 574), ('A', 759),
    ('B', 778), ('C', 778), ('D', 833), ('E', 759), ('F', 722), ('G', 815), ('H', 870), ('I', 444), ('L', 722), ('M', 981),
    ('N', 833), ('O', 833), ('P', 759), ('Q', 833), ('R', 815), ('S', 667), ('T', 722), ('V', 759), ('W', 981), ('Y', 722),
    ('a', 611), ('b', 648), ('c', 556), ('d', 667), ('e', 574), ('f', 389), ('g', 611), ('h', 685), ('i', 370), ('l', 352),
    ('m', 963), ('n', 685), ('o', 611), ('p', 667), ('r', 519), ('s', 500), ('t', 426), ('u', 685), ('v', 611), ('w', 889),
    ('x', 611), ('y', 611), ('z', 537),
];

/// Lucida Sans Typewriter (every style), from PowerPoint's PDF export.
#[rustfmt::skip]
const LUCIDA_SANS_TYPEWRITER: &[(char, u16)] = &[
    (' ', 603), ('&', 603), ('(', 603), (')', 603), ('*', 603), (',', 603), ('0', 603), (':', 603), (';', 603), ('<', 603),
    ('=', 603), ('>', 603), ('A', 603), ('B', 603), ('C', 603), ('E', 603), ('G', 603), ('L', 603), ('M', 603), ('O', 603),
    ('P', 603), ('R', 603), ('S', 603), ('T', 603), ('V', 603), ('_', 603), ('a', 603), ('b', 603), ('c', 603), ('d', 603),
    ('e', 603), ('g', 603), ('h', 603), ('i', 603), ('k', 603), ('l', 603), ('m', 603), ('n', 603), ('o', 603), ('p', 603),
    ('r', 603), ('s', 603), ('t', 603), ('u', 603), ('v', 603), ('y', 603), ('z', 603), ('\u{2022}', 603), ('\u{2026}', 603),
];

/// Elephant (every style), from PowerPoint's PDF export.
#[rustfmt::skip]
const ELEPHANT: &[(char, u16)] = &[
    (' ', 250), ('!', 323), ('&', 980), ('A', 748), ('C', 793), ('H', 1005), ('I', 536), ('S', 710), ('T', 802), ('V', 745),
    ('W', 1186), ('a', 575), ('c', 533), ('e', 530), ('f', 360), ('h', 649), ('i', 340), ('k', 628), ('l', 337), ('m', 946),
    ('n', 653), ('o', 570), ('p', 619), ('r', 512), ('s', 484), ('t', 403), ('u', 652), ('v', 505), ('y', 503),
];

/// Franklin Gothic Book (every style), from PowerPoint's PDF export.
#[rustfmt::skip]
const FRANKLIN_GOTHIC_BOOK: &[(char, u16)] = &[
    (' ', 250), ('(', 293), (')', 293), ('-', 250), ('D', 647), ('T', 485), ('a', 529), ('b', 537), ('c', 466), ('d', 539),
    ('e', 521), ('f', 300), ('g', 491), ('h', 540), ('i', 229), ('k', 501), ('l', 230), ('n', 542), ('o', 520), ('p', 534),
    ('r', 330), ('s', 464), ('t', 308), ('u', 542), ('w', 664), ('x', 424), ('z', 423),
];

/// Copperplate Gothic Bold (every style), from PowerPoint's PDF export.
#[rustfmt::skip]
const COPPERPLATE_GOTHIC_BOLD: &[(char, u16)] = &[
    (' ', 250), ('%', 883), ('&', 773), ('(', 333), (')', 333), ('+', 767), (',', 307), ('-', 222), ('.', 307), ('/', 759),
    ('0', 713), ('1', 713), ('2', 713), ('3', 713), ('4', 713), ('5', 713), ('7', 713), ('8', 713), ('9', 713), (':', 307),
    (';', 307), ('?', 488), ('A', 813), ('B', 806), ('C', 839), ('D', 838), ('E', 760), ('F', 728), ('G', 858), ('H', 858),
    ('I', 328), ('J', 604), ('K', 802), ('L', 708), ('M', 966), ('N', 872), ('O', 855), ('P', 765), ('Q', 855), ('R', 809),
    ('S', 720), ('T', 674), ('U', 816), ('V', 770), ('W', 1128), ('Y', 713), ('a', 694), ('b', 677), ('c', 697), ('d', 704),
    ('e', 642), ('f', 609), ('g', 720), ('h', 726), ('i', 290), ('j', 505), ('k', 685), ('l', 574), ('m', 819), ('n', 744),
    ('o', 713), ('p', 652), ('r', 687), ('s', 616), ('t', 569), ('u', 690), ('v', 650), ('w', 959), ('x', 635), ('y', 599),
    ('z', 609), ('~', 667),
];

/// Broadway (every style), from PowerPoint's PDF export.
#[rustfmt::skip]
const BROADWAY: &[(char, u16)] = &[
    (' ', 250), (',', 376), ('0', 646), ('1', 646), ('2', 646), ('3', 646), ('4', 646), ('5', 646), ('6', 646), ('7', 646),
    ('I', 412), ('T', 690), ('[', 365), (']', 365), ('_', 500), ('d', 746), ('e', 599), ('i', 367), ('t', 433), ('x', 712),
];

/// Mistral (every style), from PowerPoint's PDF export.
#[rustfmt::skip]
const MISTRAL: &[(char, u16)] = &[
    (' ', 250), (',', 221), ('B', 457), ('C', 475), ('H', 509), ('M', 594), ('R', 462), ('a', 375), ('b', 292), ('e', 246),
    ('h', 358), ('i', 279), ('l', 275), ('m', 616), ('n', 467), ('o', 353), ('r', 326),
];

/// Stencil (every style), from PowerPoint's PDF export.
#[rustfmt::skip]
const STENCIL: &[(char, u16)] = &[
    (' ', 250), ('1', 575), ('2', 575), ('E', 587), ('L', 533), ('R', 699), ('a', 619), ('e', 587), ('l', 533), ('m', 783),
    ('o', 634), ('p', 636), ('r', 699), ('t', 594), ('v', 604), ('x', 608),
];

/// Haettenschweiler (every style), from PowerPoint's PDF export.
#[rustfmt::skip]
const HAETTENSCHWEILER: &[(char, u16)] = &[
    ('/', 334), ('A', 440), ('B', 379), ('E', 326), ('G', 370), ('I', 182), ('L', 314), ('M', 570), ('N', 425), ('O', 382),
    ('P', 379), ('Q', 383), ('R', 401), ('T', 350), ('U', 391),
];

/// Century (every style), from PowerPoint's PDF export.
#[rustfmt::skip]
const CENTURY: &[(char, u16)] = &[
    (' ', 278), ('-', 333), ('3', 556), ('C', 722), ('a', 556), ('d', 574), ('e', 500), ('i', 315), ('n', 611), ('o', 500),
    ('r', 444), ('t', 389), ('u', 611), ('y', 537), ('\u{2022}', 606),
];

/// Lucida Fax regular, from PowerPoint's PDF export.
#[rustfmt::skip]
const LUCIDA_FAX_REGULAR: &[(char, u16)] = &[
    (' ', 316), (',', 316), ('.', 316), ('1', 632), ('9', 632), ('F', 563), ('a', 561), ('e', 563), ('l', 337), ('m', 970),
    ('n', 657), ('o', 626), ('r', 452), ('t', 403),
];

/// Lucida Fax Demibold (its bold face), from PowerPoint's PDF export.
#[rustfmt::skip]
const LUCIDA_FAX_DEMI: &[(char, u16)] = &[
    (' ', 332), ('/', 563), ('6', 663), ('9', 663), ('M', 918), ('T', 732), ('a', 589), ('c', 572), ('d', 685), ('e', 598),
    ('g', 633), ('i', 355), ('k', 652), ('l', 355), ('m', 1000), ('n', 687), ('o', 653), ('p', 685), ('s', 560), ('t', 426),
    ('u', 687), ('w', 848), ('y', 624),
];

/// Rockwell regular, from PowerPoint's PDF export.
#[rustfmt::skip]
const ROCKWELL: &[(char, u16)] = &[
    (' ', 250), ('&', 677), ('(', 375), (')', 375), (',', 292), ('-', 354), ('.', 292), ('/', 438), ('0', 542), ('1', 542),
    ('2', 542), ('3', 542), ('4', 542), ('5', 542), ('7', 542), ('9', 542), ('?', 469), ('A', 698), ('B', 583), ('C', 760),
    ('D', 729), ('E', 625), ('F', 552), ('G', 802), ('H', 708), ('I', 313), ('K', 625), ('L', 521), ('M', 875), ('N', 719),
    ('O', 802), ('P', 573), ('Q', 802), ('R', 604), ('S', 531), ('T', 573), ('U', 677), ('V', 708), ('W', 1000), ('Z', 563),
    ('a', 531), ('b', 646), ('c', 521), ('d', 625), ('e', 573), ('f', 292), ('g', 625), ('h', 573), ('i', 292), ('j', 292),
    ('l', 292), ('m', 865), ('n', 573), ('o', 573), ('p', 625), ('r', 417), ('s', 458), ('t', 302), ('u', 563), ('v', 542),
    ('w', 771), ('x', 552), ('y', 563), ('\u{2022}', 354),
];

/// Agency FB regular, from PowerPoint's PDF export.
#[rustfmt::skip]
const AGENCY_FB_REGULAR: &[(char, u16)] = &[
    (' ', 196), ('(', 263), (')', 263), (',', 166), ('-', 295), ('.', 166),
    ('1', 203), ('2', 390), ('3', 422), ('4', 383), ('5', 411), ('6', 424),
    ('A', 400), ('B', 425), ('C', 425), ('D', 434), ('E', 357), ('F', 340),
    ('G', 430), ('H', 442), ('I', 199), ('L', 337), ('M', 500), ('N', 437),
    ('O', 445), ('P', 410), ('R', 427), ('S', 418), ('U', 439), ('V', 390),
    ('W', 548), ('a', 375), ('b', 379), ('c', 369), ('d', 377), ('e', 373),
    ('f', 238), ('g', 377), ('h', 378), ('i', 178), ('j', 178), ('k', 335),
    ('l', 178), ('m', 583), ('n', 378), ('o', 379), ('p', 377), ('q', 377),
    ('r', 331), ('s', 359), ('t', 254), ('u', 378), ('v', 347), ('w', 505),
    ('x', 331), ('y', 347), ('z', 320),
];

/// Agency FB bold, from PowerPoint's PDF export.
#[rustfmt::skip]
const AGENCY_FB_BOLD: &[(char, u16)] = &[
    (' ', 206), ('&', 488), ('-', 308), ('.', 184), ('1', 235), ('2', 441),
    ('3', 460), ('4', 455), ('A', 451), ('B', 465), ('C', 466), ('E', 395),
    ('G', 469), ('H', 475), ('I', 210), ('L', 368), ('N', 479), ('O', 477),
    ('P', 450), ('R', 461), ('S', 457), ('T', 390), ('V', 445), ('a', 398),
    ('b', 409), ('c', 399), ('d', 408), ('e', 400), ('f', 258), ('g', 408),
    ('h', 409), ('i', 196), ('j', 196), ('k', 377), ('l', 196), ('m', 624),
    ('n', 409), ('o', 406), ('p', 408), ('q', 408), ('r', 374), ('s', 388),
    ('t', 275), ('u', 409), ('v', 389), ('w', 543), ('x', 380), ('y', 389),
];

/// Rockwell bold, from PowerPoint's PDF export.
#[rustfmt::skip]
const ROCKWELL_BOLD: &[(char, u16)] = &[
    (' ', 250), ('%', 927), (',', 354), ('-', 344), ('0', 552), ('1', 552),
    ('2', 552), ('3', 552), ('4', 552), ('5', 552), ('6', 552), ('7', 552),
    ('8', 552), ('9', 552), ('A', 698), ('B', 698), ('C', 781), ('D', 802),
    ('E', 667), ('F', 646), ('G', 844), ('I', 427), ('M', 1042), ('N', 792),
    ('P', 667), ('S', 531), ('T', 677), ('U', 677), ('W', 990), ('Y', 698),
    ('a', 583), ('c', 563), ('d', 625), ('e', 573), ('g', 625), ('h', 625),
    ('i', 354), ('l', 354), ('m', 990), ('n', 625), ('o', 573), ('p', 625),
    ('r', 448), ('s', 510), ('t', 344), ('u', 625), ('v', 573), ('w', 813),
    ('x', 563), ('y', 594), ('z', 531),
];

/// Brush Script MT regular, from PowerPoint's PDF export.
#[rustfmt::skip]
const BRUSH_SCRIPT_MT: &[(char, u16)] = &[
    (' ', 281), ('.', 333), ('A', 635), ('B', 552), ('C', 604), ('D', 646),
    ('F', 563), ('J', 375), ('L', 594), ('N', 573), ('O', 573), ('a', 406),
    ('c', 292), ('e', 292), ('f', 271), ('g', 385), ('h', 365), ('i', 229),
    ('k', 365), ('l', 229), ('m', 552), ('n', 365), ('o', 313), ('r', 292),
    ('t', 250), ('u', 385),
];

/// Script MT Bold regular, from PowerPoint's PDF export.
#[rustfmt::skip]
const SCRIPT_MT_BOLD: &[(char, u16)] = &[
    (' ', 250), (')', 479), ('+', 667), ('-', 327), ('H', 885), ('L', 635),
    ('l', 323),
];

/// Family names PowerPoint for Windows resolves to another family's measured widths when the font
/// is missing: (named family, measured family). Matched exactly, trimmed and ASCII
/// case-insensitively; no prefix matching.
const WIDTH_ALIASES: &[(&str, &str)] = &[
    // A deck naming plain "Palatino" draws (and exports to PDF) in Palatino Linotype.
    ("Palatino", "Palatino Linotype"),
    // The macOS UI font: PowerPoint for Windows draws it in Segoe UI (its PDF export embeds only
    // Segoe UI, and 42 pt bold "Compression" is Segoe UI Bold's width).
    ("Lucida Grande", "Segoe UI"),
    // The old Windows bitmap UI font: drawn (and embedded) as Microsoft Sans Serif.
    ("MS Sans Serif", "Microsoft Sans Serif"),
    // Bitstream's Futura Book / Light / Medium / Medium Italic: drawn in Century Gothic (regular and bold).
    ("Futura Bk BT", "Century Gothic"),
    ("Futura Lt BT", "Century Gothic"),
    ("Futura Md BT", "Century Gothic"),
    ("Futura MdIt BT", "Century Gothic"),
    // Drawn in Cambria; the abbreviated "NewCenturySchlbk" is not mapped.
    ("New Century Schoolbook", "Cambria"),
];

/// The table for `family` in the bold/italic style: an italic style without its own table shares
/// the upright one (bold italic -> bold, italic -> regular).
fn table(family: &str, bold: bool, italic: bool) -> Option<&'static [(char, u16)]> {
    let f = family_entry(family)?;
    Some(match (bold, italic) {
        (true, true) => f.bold_italic.unwrap_or(f.bold),
        (false, true) => f.italic.unwrap_or(f.regular),
        (true, false) => f.bold,
        (false, false) => f.regular,
    })
}

fn family_entry(family: &str) -> Option<&'static Family> {
    let family = family.trim();
    let family = WIDTH_ALIASES.iter().find(|(alias, _)| alias.eq_ignore_ascii_case(family)).map_or(family, |(_, target)| target);
    FAMILIES.iter().find(|f| f.name.eq_ignore_ascii_case(family))
}

/// PowerPoint's advance of `ch` in `family` (bold or not; italic shares the upright widths), in
/// 1/1000 em, when the family has a measured table and the table has the character.
pub fn measured_advance(family: &str, bold: bool, ch: char) -> Option<u16> {
    measured_advance_styled(family, bold, false, ch)
}

/// PowerPoint's advance of `ch` in `family` for the bold/italic style, in 1/1000 em, when the
/// family has a measured table and the table has the character. Italic uses the family's italic
/// table when it has one, else the upright widths.
pub fn measured_advance_styled(family: &str, bold: bool, italic: bool, ch: char) -> Option<u16> {
    lookup(table(family, bold, italic)?, ch)
}

fn lookup(t: &[(char, u16)], ch: char) -> Option<u16> {
    t.binary_search_by_key(&ch, |e| e.0).ok().and_then(|i| t.get(i)).map(|e| e.1)
}

/// Does `family` have a measured width table?
pub fn has_measured_widths(family: &str) -> bool {
    table(family, false, false).is_some()
}

/// Advances for text in a measured family drawn with a substitute face.
#[derive(Clone, Copy, Debug)]
pub struct MeasuredWidths {
    table: &'static [(char, u16)],
    /// Table width over the substitute's width, averaged over a–z and A–Z: characters missing
    /// from the table take the substitute's advance times this.
    ratio: f64,
    upem: f64,
    /// The family's measured kern pairs (see [`Self::kern`]).
    kern: &'static [((char, char), i16)],
}

impl MeasuredWidths {
    /// The widths for `family` drawn with `face`, or none when the family has no table or `face`
    /// is the family itself (it is installed, so its own advances are right).
    pub fn for_face(family: &str, bold: bool, face: &FontFace) -> Option<Self> {
        Self::for_face_styled(family, bold, false, face)
    }

    /// The widths for `family` in the bold/italic style drawn with `face` (the italic table when
    /// the family has one, else the upright widths), or none as for [`Self::for_face`].
    pub fn for_face_styled(family: &str, bold: bool, italic: bool, face: &FontFace) -> Option<Self> {
        if face.family.eq_ignore_ascii_case(family.trim()) {
            return None;
        }
        let table = table(family, bold, italic)?;
        let upem = if face.upem.is_finite() && face.upem > 0.0 { face.upem } else { 1000.0 };
        let (mut want, mut have) = (0.0, 0.0);
        for c in ('a'..='z').chain('A'..='Z') {
            let Some(w) = lookup(table, c) else { continue };
            let g = face.glyph_for(c);
            if g == 0 {
                continue;
            }
            let a = face.advance(g) * face.x_scale() / upem * 1000.0;
            if a.is_finite() && a > 0.0 {
                want += w as f64;
                have += a;
            }
        }
        let ratio = if have > 0.0 && want > 0.0 { want / have } else { 1.0 };
        let kern = family_entry(family).map_or(&[][..], |f| {
            if italic && (f.italic.is_some() || f.bold_italic.is_some()) {
                // Upright measurements do not describe the family's distinct italic widths.
                &[]
            } else if bold {
                f.kern_bold
            } else {
                f.kern
            }
        });
        Some(Self { table, ratio, upem, kern })
    }

    /// Table width over the substitute's width, averaged over a–z and A–Z (1 when the face has
    /// none of those letters).
    pub fn ratio(&self) -> f64 {
        self.ratio
    }

    /// The advance of `ch`, in the face's font units, where the substitute face advances it by
    /// `substitute` font units (as drawn: times its [`FontFace::x_scale`]).
    pub fn advance(&self, ch: char, substitute: f64) -> f64 {
        match self.table.binary_search_by_key(&ch, |e| e.0).ok().and_then(|i| self.table.get(i)) {
            Some(&(_, w)) => w as f64 / 1000.0 * self.upem,
            None => {
                let w = substitute * self.ratio;
                if w.is_finite() { w } else { substitute }
            }
        }
    }

    /// A cluster's advance, in font units, from the substitute's advance for it: the table width
    /// when the cluster is one character in the table, else the substitute's times the mean ratio.
    pub fn cluster_advance(&self, chars: &[char], substitute: f64) -> f64 {
        if chars.len() > 1 && chars.iter().all(|c| self.has(*c)) {
            return chars.iter().map(|c| self.advance(*c, 0.0)).sum();
        }
        match chars {
            [c] => self.advance(*c, substitute),
            _ => self.advance('\u{FFFF}', substitute),
        }
    }

    /// Identifies the width table in use (one per measured family and style), so callers can
    /// cache what they derive from it: equal for the same family and style.
    pub fn table_id(&self) -> usize {
        self.table.as_ptr() as usize
    }

    /// The measured pair kern between `a` and `b`, in the face's font units (as [`Self::advance`];
    /// positive is looser): space added after `a` when it is followed by `b` in a kerned run. 0 for
    /// pairs not in the table.
    pub fn kern(&self, a: char, b: char) -> f64 {
        match self.kern.binary_search_by_key(&(a, b), |e| e.0).ok().and_then(|i| self.kern.get(i)) {
            Some(&(_, k)) => f64::from(k) / 1000.0 * self.upem,
            None => 0.0,
        }
    }

    /// Does the table have `ch`?
    pub fn has(&self, ch: char) -> bool {
        self.table.binary_search_by_key(&ch, |e| e.0).is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables_are_sorted_for_lookup() {
        for f in FAMILIES {
            for t in [Some(f.regular), Some(f.bold), f.italic, f.bold_italic].into_iter().flatten() {
                assert!(t.windows(2).all(|w| w[0].0 < w[1].0), "{}", f.name);
            }
            for kern in [f.kern, f.kern_bold] {
                assert!(kern.windows(2).all(|w| w[0].0 < w[1].0), "{} kern", f.name);
                assert!(kern.iter().all(|((_, b), _)| !b.is_whitespace()), "{} kern", f.name);
            }
        }
    }

    #[test]
    fn lookups_match_case_insensitively() {
        assert_eq!(measured_advance("comic sans ms", false, 'W'), Some(1040));
        assert_eq!(measured_advance("Comic Sans MS", true, ' '), Some(434));
        assert_eq!(measured_advance("Comic Sans MS", false, 'ñ'), None);
        assert_eq!(measured_advance("Papyrus", false, 'a'), None);
        assert!(has_measured_widths("COMIC SANS MS") && !has_measured_widths("Calibri"));
    }

    #[test]
    fn missing_characters_scale_the_substitute() {
        let face = crate::FontDb::global().document_face("Comic Sans MS", "Regular");
        let Some(m) = MeasuredWidths::for_face("Comic Sans MS", false, &face) else { return };
        let w = m.advance('é', 500.0);
        assert!(w.is_finite() && w > 0.0);
        assert!(m.advance('a', f64::NAN).is_finite());
    }
}
