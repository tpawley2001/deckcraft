//! Measured advance widths for families PowerPoint always has (they ship with Windows) but that
//! DeckCraft cannot bundle. Text in such a family is drawn with its substitute face's outlines
//! (see [`crate::FontDb::document_face`]) but advances by the widths PowerPoint uses, so lines
//! break, centre and wrap where PowerPoint puts them.
//!
//! Widths are in 1/1000 em, read from the font `Widths` arrays of PDFs PowerPoint exported
//! (observed behaviour; no font data is copied). Italic has the upright widths in those PDFs.
//! Families covered: Comic Sans MS, Verdana, Arial Black, Tahoma (no italic) and Arial Narrow.

use crate::FontFace;

/// One family's measured widths: sorted `(char, advance)` pairs for the upright and bold styles.
struct Family {
    name: &'static str,
    regular: &'static [(char, u16)],
    bold: &'static [(char, u16)],
}

const FAMILIES: &[Family] = &[
    Family { name: "Comic Sans MS", regular: COMIC_SANS_REGULAR, bold: COMIC_SANS_BOLD },
    Family { name: "Verdana", regular: VERDANA_REGULAR, bold: VERDANA_BOLD },
    Family { name: "Arial Black", regular: ARIAL_BLACK, bold: ARIAL_BLACK },
    Family { name: "Tahoma", regular: TAHOMA_REGULAR, bold: TAHOMA_BOLD },
    Family { name: "Arial Narrow", regular: ARIAL_NARROW_REGULAR, bold: ARIAL_NARROW_BOLD },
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
    (']', 376), ('_', 627), ('a', 512), ('b', 593), ('c', 514), ('d', 587), ('e', 548), ('f', 508), ('g', 531), ('h', 578),
    ('i', 280), ('j', 403), ('k', 540), ('l', 274), ('m', 777), ('n', 523), ('o', 526), ('p', 535), ('q', 520), ('r', 480),
    ('s', 487), ('t', 471), ('u', 520), ('v', 486), ('w', 684), ('x', 590), ('y', 521), ('z', 538), ('|', 421), ('~', 598),
];

/// Comic Sans MS Bold (also bold italic), from PowerPoint's PDF export.
#[rustfmt::skip]
const COMIC_SANS_BOLD: &[(char, u16)] = &[
    (' ', 434), ('!', 238), ('#', 843), ('$', 693), ('%', 820), ('&', 654), ('\'', 434), ('(', 366), (')', 366), ('+', 610),
    (',', 434), ('-', 610), ('.', 434), ('/', 512), ('0', 610), ('1', 610), ('2', 610), ('3', 610), ('4', 610), ('5', 610),
    ('6', 610), ('7', 610), ('8', 610), ('9', 610), (':', 434), (';', 434), ('<', 610), ('=', 610), ('?', 566), ('A', 731),
    ('B', 630), ('C', 619), ('D', 722), ('E', 625), ('F', 607), ('G', 680), ('H', 768), ('I', 546), ('J', 665), ('K', 611),
    ('L', 551), ('M', 883), ('N', 813), ('O', 798), ('P', 533), ('Q', 876), ('R', 640), ('S', 693), ('T', 696), ('U', 737),
    ('V', 675), ('W', 1040), ('X', 724), ('Y', 635), ('Z', 693), ('[', 376), ('\\', 550), (']', 376), ('a', 556), ('b', 593),
    ('c', 514), ('d', 587), ('e', 559), ('f', 508), ('g', 531), ('h', 578), ('i', 280), ('j', 403), ('k', 540), ('l', 274),
    ('m', 777), ('n', 523), ('o', 526), ('p', 535), ('q', 520), ('r', 480), ('s', 487), ('t', 471), ('u', 520), ('v', 486),
    ('w', 684), ('x', 590), ('y', 553), ('z', 538), ('~', 610),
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
    ('s', 521), ('t', 394), ('u', 633), ('v', 592), ('w', 818), ('x', 592), ('y', 592), ('z', 525), ('~', 818), ('©', 1000),
    ('®', 1000),
];

/// Verdana Bold (also bold italic), from PowerPoint's PDF export.
#[rustfmt::skip]
const VERDANA_BOLD: &[(char, u16)] = &[
    (' ', 342), ('#', 867), ('$', 711), ('%', 1272), ('&', 862), ('\'', 332), ('(', 543), (')', 543), ('+', 867), (',', 361),
    ('-', 480), ('.', 361), ('/', 689), ('0', 711), ('1', 711), ('2', 711), ('3', 711), ('4', 711), ('5', 711), ('6', 711),
    ('7', 711), ('8', 711), ('9', 711), (':', 402), (';', 402), ('=', 867), ('?', 617), ('@', 964), ('A', 776), ('B', 762),
    ('C', 724), ('D', 830), ('E', 683), ('F', 650), ('G', 811), ('H', 837), ('I', 546), ('J', 555), ('K', 771), ('L', 637),
    ('M', 948), ('N', 847), ('O', 850), ('P', 733), ('Q', 850), ('R', 782), ('S', 710), ('T', 682), ('U', 812), ('V', 764),
    ('W', 1128), ('X', 764), ('Y', 737), ('Z', 692), ('_', 711), ('a', 668), ('b', 699), ('c', 588), ('d', 699), ('e', 664),
    ('f', 422), ('g', 699), ('h', 712), ('i', 342), ('j', 403), ('k', 671), ('l', 342), ('m', 1058), ('n', 712), ('o', 687),
    ('p', 699), ('q', 699), ('r', 497), ('s', 593), ('t', 456), ('u', 712), ('v', 650), ('w', 980), ('x', 669), ('y', 651),
    ('z', 597), ('®', 964),
];

/// Arial Black (every style: PowerPoint embeds only the regular face), from PowerPoint's PDF export.
#[rustfmt::skip]
const ARIAL_BLACK: &[(char, u16)] = &[
    (' ', 333), ('!', 333), ('#', 660), ('%', 1000), ('(', 389), (')', 389), ('*', 556), ('+', 660), (',', 333), ('-', 333),
    ('.', 333), ('/', 278), ('0', 667), ('1', 667), ('2', 667), ('3', 667), ('4', 667), ('5', 667), ('6', 667), ('7', 667),
    ('8', 667), ('9', 667), (':', 333), (';', 333), ('<', 660), ('=', 660), ('>', 660), ('?', 611), ('A', 778), ('B', 778),
    ('C', 778), ('D', 778), ('E', 722), ('F', 667), ('G', 833), ('H', 833), ('I', 389), ('J', 667), ('K', 833), ('L', 667),
    ('M', 944), ('N', 833), ('O', 833), ('P', 722), ('Q', 833), ('R', 778), ('S', 722), ('T', 722), ('U', 833), ('V', 778),
    ('W', 1000), ('X', 778), ('Y', 778), ('Z', 722), ('_', 500), ('a', 667), ('b', 667), ('c', 667), ('d', 667), ('e', 667),
    ('f', 389), ('g', 667), ('h', 667), ('i', 333), ('j', 333), ('k', 667), ('l', 333), ('m', 1000), ('n', 667), ('o', 667),
    ('p', 667), ('q', 667), ('r', 444), ('s', 611), ('t', 444), ('u', 667), ('v', 611), ('w', 944), ('x', 667), ('y', 611),
    ('z', 556), ('®', 800), ('é', 667),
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
    (']', 383), ('_', 546), ('a', 525), ('b', 553), ('c', 461), ('d', 553), ('e', 526), ('f', 318), ('g', 553), ('h', 558),
    ('i', 229), ('j', 282), ('k', 498), ('l', 229), ('m', 840), ('n', 558), ('o', 543), ('p', 553), ('q', 553), ('r', 360),
    ('s', 446), ('t', 334), ('u', 558), ('v', 498), ('w', 742), ('x', 495), ('y', 498), ('z', 444), ('{', 480), ('|', 382),
    ('}', 480), ('~', 728), ('«', 573), ('°', 471), ('±', 728), ('»', 573), ('¼', 1000), ('½', 1000), ('É', 561), ('à', 525),
    ('è', 526), ('é', 526), ('î', 229), ('ö', 543), ('ü', 558),
];

/// Tahoma Bold, from PowerPoint's PDF export.
#[rustfmt::skip]
const TAHOMA_BOLD: &[(char, u16)] = &[
    (' ', 293), ('!', 343), ('"', 489), ('#', 818), ('%', 1199), ('&', 781), ('\'', 275), ('(', 454), (')', 454), ('*', 637),
    ('+', 818), (',', 313), ('-', 431), ('.', 313), ('/', 577), ('0', 637), ('1', 637), ('2', 637), ('3', 637), ('4', 637),
    ('5', 637), ('6', 637), ('7', 637), ('8', 637), ('9', 637), (':', 363), (';', 363), ('<', 818), ('=', 818), ('>', 818),
    ('?', 566), ('@', 920), ('A', 685), ('B', 686), ('C', 667), ('D', 757), ('E', 615), ('F', 581), ('G', 745), ('H', 764),
    ('I', 483), ('J', 500), ('K', 696), ('L', 572), ('M', 893), ('N', 771), ('O', 770), ('P', 657), ('Q', 770), ('R', 726),
    ('S', 633), ('T', 612), ('U', 739), ('V', 675), ('W', 1028), ('X', 685), ('Y', 670), ('Z', 623), ('[', 454), (']', 454),
    ('a', 599), ('b', 632), ('c', 527), ('d', 629), ('e', 594), ('f', 382), ('g', 629), ('h', 640), ('i', 302), ('j', 363),
    ('k', 603), ('l', 302), ('m', 954), ('n', 640), ('o', 617), ('p', 629), ('q', 629), ('r', 434), ('s', 515), ('t', 416),
    ('u', 640), ('v', 579), ('w', 890), ('x', 605), ('y', 576), ('z', 526), ('{', 623), ('|', 637), ('}', 623), ('~', 818),
    ('«', 703), ('®', 929), ('±', 818), ('è', 594), ('é', 594),
];

/// Arial Narrow (also italic: identical widths), from PowerPoint's PDF export.
#[rustfmt::skip]
const ARIAL_NARROW_REGULAR: &[(char, u16)] = &[
    (' ', 228), ('!', 228), ('#', 456), ('$', 456), ('%', 729), ('&', 547), ('(', 273), (')', 273), (',', 228), ('-', 273),
    ('.', 228), ('/', 228), ('0', 456), ('1', 456), ('2', 456), ('3', 456), ('4', 456), ('5', 456), ('6', 456), ('7', 456),
    ('8', 456), ('9', 456), (':', 228), (';', 228), ('<', 479), ('=', 479), ('>', 479), ('?', 456), ('A', 547), ('B', 547),
    ('C', 592), ('D', 592), ('E', 547), ('F', 501), ('G', 638), ('H', 592), ('I', 228), ('J', 410), ('K', 547), ('L', 456),
    ('M', 683), ('N', 592), ('O', 638), ('P', 547), ('Q', 638), ('R', 592), ('S', 547), ('T', 501), ('U', 592), ('V', 547),
    ('W', 774), ('X', 547), ('Y', 547), ('[', 228), (']', 228), ('_', 456), ('a', 456), ('b', 456), ('c', 410), ('d', 456),
    ('e', 456), ('f', 228), ('g', 456), ('h', 456), ('i', 182), ('j', 182), ('k', 410), ('l', 182), ('m', 683), ('n', 456),
    ('o', 456), ('p', 456), ('q', 456), ('r', 273), ('s', 410), ('t', 228), ('u', 456), ('v', 410), ('w', 592), ('x', 410),
    ('y', 410), ('z', 410), ('~', 479),
];

/// Arial Narrow Bold (also bold italic: identical widths), from PowerPoint's PDF export.
#[rustfmt::skip]
const ARIAL_NARROW_BOLD: &[(char, u16)] = &[
    (' ', 228), ('!', 273), ('#', 456), ('$', 456), ('%', 729), ('&', 592), ('(', 273), (')', 273), ('+', 479), (',', 228),
    ('-', 273), ('.', 228), ('/', 228), ('0', 456), ('1', 456), ('2', 456), ('3', 456), ('4', 456), ('5', 456), ('6', 456),
    ('7', 456), ('8', 456), ('9', 456), (':', 273), (';', 273), ('=', 479), ('?', 501), ('@', 800), ('A', 592), ('B', 592),
    ('C', 592), ('D', 592), ('E', 547), ('F', 501), ('G', 638), ('H', 592), ('I', 228), ('J', 456), ('K', 592), ('L', 501),
    ('M', 683), ('N', 592), ('O', 638), ('P', 547), ('Q', 638), ('R', 592), ('S', 547), ('T', 501), ('U', 592), ('V', 547),
    ('W', 774), ('X', 547), ('Y', 547), ('Z', 501), ('_', 456), ('a', 456), ('b', 501), ('c', 456), ('d', 501), ('e', 456),
    ('f', 273), ('g', 501), ('h', 501), ('i', 228), ('j', 228), ('k', 456), ('l', 228), ('m', 729), ('n', 501), ('o', 501),
    ('p', 501), ('q', 501), ('r', 319), ('s', 456), ('t', 273), ('u', 501), ('v', 456), ('w', 638), ('x', 456), ('y', 456),
    ('z', 410), ('ü', 501),
];

fn table(family: &str, bold: bool) -> Option<&'static [(char, u16)]> {
    let f = FAMILIES.iter().find(|f| f.name.eq_ignore_ascii_case(family.trim()))?;
    Some(if bold { f.bold } else { f.regular })
}

/// PowerPoint's advance of `ch` in `family` (bold or not; italic shares the upright widths), in
/// 1/1000 em, when the family has a measured table and the table has the character.
pub fn measured_advance(family: &str, bold: bool, ch: char) -> Option<u16> {
    let t = table(family, bold)?;
    t.binary_search_by_key(&ch, |e| e.0).ok().and_then(|i| t.get(i)).map(|e| e.1)
}

/// PowerPoint's advance of `ch` in `family` for the bold/italic style, in 1/1000 em.
/// Acceptance-test stub: to be implemented.
pub fn measured_advance_styled(family: &str, bold: bool, italic: bool, ch: char) -> Option<u16> {
    let _ = (family, bold, italic, ch);
    todo!("measured_advance_styled")
}

/// Does `family` have a measured width table?
pub fn has_measured_widths(family: &str) -> bool {
    table(family, false).is_some()
}

/// Advances for text in a measured family drawn with a substitute face.
#[derive(Clone, Copy, Debug)]
pub struct MeasuredWidths {
    table: &'static [(char, u16)],
    /// Table width over the substitute's width, averaged over a–z and A–Z: characters missing
    /// from the table take the substitute's advance times this.
    ratio: f64,
    upem: f64,
}

impl MeasuredWidths {
    /// The widths for `family` drawn with `face`, or none when the family has no table or `face`
    /// is the family itself (it is installed, so its own advances are right).
    pub fn for_face(family: &str, bold: bool, face: &FontFace) -> Option<Self> {
        if face.family.eq_ignore_ascii_case(family.trim()) {
            return None;
        }
        let table = table(family, bold)?;
        let upem = if face.upem.is_finite() && face.upem > 0.0 { face.upem } else { 1000.0 };
        let (mut want, mut have) = (0.0, 0.0);
        for c in ('a'..='z').chain('A'..='Z') {
            let Some(w) = measured_advance(family, bold, c) else { continue };
            let g = face.glyph_for(c);
            if g == 0 {
                continue;
            }
            let a = face.advance(g) / upem * 1000.0;
            if a.is_finite() && a > 0.0 {
                want += w as f64;
                have += a;
            }
        }
        let ratio = if have > 0.0 && want > 0.0 { want / have } else { 1.0 };
        Some(Self { table, ratio, upem })
    }

    /// The widths for `family` in the bold/italic style drawn with `face`.
    /// Acceptance-test stub: to be implemented.
    pub fn for_face_styled(family: &str, bold: bool, italic: bool, face: &FontFace) -> Option<Self> {
        let _ = (family, bold, italic, face);
        todo!("for_face_styled")
    }

    /// The advance of `ch`, in the face's font units, where the substitute face advances it by
    /// `substitute` font units.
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
            for t in [f.regular, f.bold] {
                assert!(t.windows(2).all(|w| w[0].0 < w[1].0), "{}", f.name);
            }
        }
    }

    #[test]
    fn lookups_match_case_insensitively() {
        assert_eq!(measured_advance("comic sans ms", false, 'W'), Some(1040));
        assert_eq!(measured_advance("Comic Sans MS", true, ' '), Some(434));
        assert_eq!(measured_advance("Comic Sans MS", false, 'é'), None);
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
