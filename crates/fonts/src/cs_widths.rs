//! Measured advance widths for the complex-script letters of a family whose substitute face lacks
//! them. PowerPoint draws Hebrew in Arial with Arial's own Hebrew glyphs; DeckCraft's Arial
//! substitute has no Hebrew, so another face draws those letters, but they advance by PowerPoint's
//! widths and lines wrap where PowerPoint wraps them.
//!
//! These tables are separate from the core-family list ([`crate::has_measured_widths`]): that list
//! also picks stand-in faces, and the Latin text of these families keeps its substitute's advances.
//!
//! Widths are in 1/1000 em, read from the font `Widths` arrays of PDFs PowerPoint exported
//! (observed behaviour; no font data is copied). Italic shares the upright widths.

/// One family's measured complex-script widths: sorted `(char, advance)` pairs.
struct CsFamily {
    name: &'static str,
    regular: &'static [(char, u16)],
    bold: &'static [(char, u16)],
}

const CS_FAMILIES: &[CsFamily] = &[CsFamily { name: "Arial", regular: ARIAL_HEBREW_REGULAR, bold: ARIAL_HEBREW_BOLD }];

const ARIAL_HEBREW_REGULAR: &[(char, u16)] = &[
    ('\u{05BE}', 383),
    ('\u{05D0}', 563),
    ('\u{05D1}', 542),
    ('\u{05D2}', 399),
    ('\u{05D3}', 508),
    ('\u{05D4}', 602),
    ('\u{05D5}', 247),
    ('\u{05D6}', 382),
    ('\u{05D7}', 599),
    ('\u{05D8}', 590),
    ('\u{05D9}', 247),
    ('\u{05DA}', 509),
    ('\u{05DB}', 461),
    ('\u{05DC}', 463),
    ('\u{05DD}', 599),
    ('\u{05DE}', 601),
    ('\u{05DF}', 247),
    ('\u{05E0}', 353),
    ('\u{05E1}', 574),
    ('\u{05E2}', 529),
    ('\u{05E3}', 566),
    ('\u{05E4}', 546),
    ('\u{05E6}', 479),
    ('\u{05E7}', 550),
    ('\u{05E8}', 509),
    ('\u{05E9}', 694),
    ('\u{05EA}', 643),
];

const ARIAL_HEBREW_BOLD: &[(char, u16)] = &[
    ('\u{05BE}', 447),
    ('\u{05D0}', 583),
    ('\u{05D1}', 576),
    ('\u{05D2}', 457),
    ('\u{05D3}', 550),
    ('\u{05D4}', 614),
    ('\u{05D5}', 273),
    ('\u{05D6}', 413),
    ('\u{05D7}', 616),
    ('\u{05D8}', 626),
    ('\u{05D9}', 273),
    ('\u{05DA}', 521),
    ('\u{05DB}', 491),
    ('\u{05DC}', 496),
    ('\u{05DD}', 611),
    ('\u{05DE}', 630),
    ('\u{05DF}', 273),
    ('\u{05E0}', 386),
    ('\u{05E1}', 613),
    ('\u{05E2}', 543),
    ('\u{05E3}', 594),
    ('\u{05E4}', 587),
    ('\u{05E6}', 512),
    ('\u{05E7}', 573),
    ('\u{05E8}', 521),
    ('\u{05E9}', 715),
    ('\u{05EA}', 673),
];

fn cs_table(family: &str, bold: bool) -> Option<&'static [(char, u16)]> {
    let f = CS_FAMILIES.iter().find(|f| f.name.eq_ignore_ascii_case(family.trim()))?;
    Some(if bold { f.bold } else { f.regular })
}

/// `family` (case-insensitive, trimmed) has measured complex-script widths.
pub fn has_measured_cs_widths(family: &str) -> bool {
    cs_table(family, false).is_some()
}

/// PowerPoint's advance of complex-script character `ch` in `family` (bold or not; italic shares
/// the upright widths), in 1/1000 em, when the family has a table that holds the character.
pub fn measured_cs_advance(family: &str, bold: bool, _italic: bool, ch: char) -> Option<u16> {
    let t = cs_table(family, bold)?;
    t.binary_search_by_key(&ch, |&(c, _)| c).ok().and_then(|i| t.get(i)).map(|&(_, w)| w)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables_are_sorted_for_lookup() {
        for f in CS_FAMILIES {
            for t in [f.regular, f.bold] {
                assert!(t.windows(2).all(|w| w[0].0 < w[1].0), "{}", f.name);
            }
        }
    }

    #[test]
    fn hebrew_in_arial_only() {
        assert_eq!(measured_cs_advance(" arial ", false, false, 'א'), Some(563));
        assert_eq!(measured_cs_advance("Arial", true, true, 'ש'), Some(715));
        assert_eq!(measured_cs_advance("Arial", false, false, 'ץ'), None);
        assert_eq!(measured_cs_advance("Arial", false, false, 'a'), None);
        assert_eq!(measured_cs_advance("Tahoma", false, false, 'א'), None);
        assert!(has_measured_cs_widths("ARIAL") && !has_measured_cs_widths("Calibri"));
    }
}
