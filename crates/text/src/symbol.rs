use super::{FontFace, UnicodeSegmentation};

/// Is `family` a symbol font (characters at U+F000 + code)?
pub(crate) fn is_symbol_font(family: &str) -> bool {
    let f = family.to_ascii_lowercase();
    f.starts_with("wingdings") || f == "symbol" || f.starts_with("webdings") || f.starts_with("marlett") || is_zapf_font(family)
}

/// Is `family` the legacy "Zapf Dingbats" font (also named "ZapfDingbats", "ITC Zapf Dingbats"), or its clone "Monotype Sorts"?
/// Its codes follow the Adobe ZapfDingbats encoding ([`zapf_unicode`]), not the Symbol one.
pub(crate) fn is_zapf_font(family: &str) -> bool {
    matches!(family.trim().to_ascii_lowercase().as_str(), "zapf dingbats" | "zapfdingbats" | "itc zapf dingbats" | "monotype sorts")
}

/// Which legacy encoding a run's codes are in when its symbol font is not installed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SymbolCodes {
    /// The Adobe Symbol encoding ([`symbol_unicode`]).
    Symbol,
    /// The Adobe ZapfDingbats encoding ([`zapf_unicode`]).
    Zapf,
    /// The Windows "Marlett" caption and menu glyph font ([`marlett_unicode`]).
    Marlett,
    /// A Wingdings, Wingdings 2, Wingdings 3 or Webdings `a:sym` font: its private-use codes draw
    /// the look-alike a bullet in that font draws ([`map_symbol_bullet`]).
    Dingbats(DingbatFont),
}

/// The picture fonts whose `a:sym` codes draw their bullet look-alikes when absent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DingbatFont {
    Wingdings,
    Wingdings2,
    Wingdings3,
    Webdings,
}

impl DingbatFont {
    /// The font `family` names, if it is one of these.
    pub(crate) fn of(family: &str) -> Option<Self> {
        Some(match family.trim().to_ascii_lowercase().as_str() {
            "wingdings" => Self::Wingdings,
            "wingdings 2" => Self::Wingdings2,
            "wingdings 3" => Self::Wingdings3,
            "webdings" => Self::Webdings,
            _ => return None,
        })
    }

    /// The family name, as [`map_symbol_bullet`] and [`wingdings_advance`] take it.
    pub(crate) const fn family(self) -> &'static str {
        match self {
            Self::Wingdings => "Wingdings",
            Self::Wingdings2 => "Wingdings 2",
            Self::Wingdings3 => "Wingdings 3",
            Self::Webdings => "Webdings",
        }
    }
}

/// Is `family` the Windows "Marlett" caption and menu glyph font?
pub(crate) fn is_marlett_font(family: &str) -> bool {
    family.trim().eq_ignore_ascii_case("marlett")
}

/// The real-Unicode character drawn for the Marlett font's code `code` when Marlett is not
/// installed. Old .ppt decks put a Marlett "h" (0x68, a small round dot) in front of list lines;
/// PowerPoint draws the dot. Code 0x70 is a size grip, approximated by a black lower-right
/// triangle rather than its diagonal hatching. Mapped fallback glyphs occupy one em. Only the
/// codes listed have a look-alike; `None` for the rest, which draw as themselves.
pub(crate) const fn marlett_unicode(code: u32) -> Option<u32> {
    Some(match code {
        0x61 => 0x2713,
        0x68 => 0x2022,
        0x70 => 0x25E2,
        0x72 => 0x2715,
        _ => return None,
    })
}

/// The real-Unicode character the Zapf Dingbats font's code `code` (0x20–0xFE) maps to, in the
/// Adobe ZapfDingbats encoding (Unicode, Inc.'s `MAPPINGS/VENDORS/ADOBE/zdingbat.txt`). Most codes
/// sit at a fixed offset into the Dingbats block (0x21–0x7E at U+2701–U+275E, 0xA1–0xFE at
/// U+2761–U+27BE); the shapes that block left out are elsewhere (U+25xx geometric shapes, card
/// suits, circled digits, arrows). `None` for codes with no entry.
pub(crate) const fn zapf_unicode(code: u32) -> Option<u32> {
    Some(match code {
        0x20 => 0x20,
        0x25 => 0x260E,
        0x2A => 0x261B,
        0x2B => 0x261E,
        0x48 => 0x2605,
        0x6C => 0x25CF,
        0x6E => 0x25A0,
        0x73 => 0x25B2,
        0x74 => 0x25BC,
        0x75 => 0x25C6,
        0x77 => 0x25D7,
        0x21..=0x7E => code + 0x26E0,
        0xA8 => 0x2663,
        0xA9 => 0x2666,
        0xAA => 0x2665,
        0xAB => 0x2660,
        0xAC..=0xB5 => code - 0xAC + 0x2460,
        0xD5 => 0x2192,
        0xD6 => 0x2194,
        0xD7 => 0x2195,
        0xF0 => return None,
        0xA1..=0xFE => code + 0x26C0,
        _ => return None,
    })
}

/// Does `face` draw the symbol-font character `c` (a U+F0xx private-use code)? Either directly at
/// the PUA, or, when the face has no private-use mapping (Apple's "Symbol" maps its glyphs to real
/// Unicode), at the Adobe Symbol encoding's real character, or at the ASCII character itself when
/// `c`'s code is plain printable ASCII (0x20–0x7E with no table entry).
pub(crate) fn covers_symbol(face: &FontFace, c: char) -> bool {
    symbol_font_draw(face, (c as u32) & 0xFF).is_some()
}

/// The character `ch` is drawn as when the item's face is the `a:sym` symbol font `sym`: a U+F0xx
/// private-use code becomes the face's glyph — at the PUA, or at the real Unicode the Symbol font
/// maps it to (Apple's "Symbol"). `None` when `ch` is not such a character or the face is not that
/// font, so the run's other characters pass through unchanged.
pub(crate) fn symbol_map_char(face: &FontFace, ch: char, sym: Option<&str>) -> Option<char> {
    let code = ch as u32;
    if !(0xF000..=0xF0FF).contains(&code) {
        return None;
    }
    let sym = sym?;
    if !is_symbol_font(sym) || !face.family.eq_ignore_ascii_case(sym) {
        return None;
    }
    symbol_font_draw(face, code)
}

/// The character a Symbol-font run's character `ch` draws as when no Symbol face is installed:
/// U+0020–U+00FF are the font's codes, drawn as their Unicode equivalents ("a" as α, "-" as the
/// minus sign), and U+F020–U+F0FF, the private-use form PowerPoint stores (U+F000 + code), draw
/// exactly as their low byte (U+F073 as σ, U+F031 as "1"); codes with no entry, and other
/// characters, draw as themselves.
pub(crate) fn symbol_code_char(ch: char, codes: SymbolCodes) -> char {
    let code = ch as u32;
    let (code, pua) = match code {
        0x20..=0xFF => (code, false),
        0xF020..=0xF0FF => (code - 0xF000, true),
        _ => return ch,
    };
    if let SymbolCodes::Dingbats(font) = codes {
        // Only the private-use codes are the font's; its space stays a space.
        if !pua {
            return ch;
        }
        if code == 0x20 {
            return ' ';
        }
        return map_symbol_bullet(&ch.to_string(), Some(font.family())).chars().next().unwrap_or(ch);
    }
    if codes == SymbolCodes::Zapf {
        return zapf_unicode(code).and_then(char::from_u32).unwrap_or(ch);
    }
    if codes == SymbolCodes::Marlett {
        return marlett_unicode(code).and_then(char::from_u32).unwrap_or(ch);
    }
    if let Some(mapped) = symbol_unicode(code).and_then(char::from_u32) {
        return mapped;
    }
    if pua && (0x20..=0x7E).contains(&code) {
        return char::from_u32(code).unwrap_or(ch);
    }
    ch
}

/// The real-Unicode character the Symbol font's code `code` (0x00–0xFF) maps to, in the Adobe
/// Symbol encoding (Unicode, Inc.'s `MAPPINGS/VENDORS/ADOBE/symbol.txt`; Apple's Mac OS Symbol
/// shares this layout, with a few alternative Unicode choices — see `symbol_unicode_alts`): the
/// codes a document stores as U+F000 + code draw the same glyphs at these Unicode points. Apple's
/// "Symbol" on macOS has no private-use mapping at all — it maps the glyphs to these real characters
/// instead — so a document's U+F0xx symbol characters must be remapped to them there (PowerPoint
/// does the same against whatever the installed Symbol font covers). Only the non-ASCII, non-CUS
/// entries are listed: printable ASCII passes through as its own code. Adobe's table puts the
/// bracket, brace and arrow pieces and the serif/sans-serif marks in its Corporate Use Subarea;
/// those take Apple's real-Unicode mapping. The radical extender (0x60) and 0xF0/0xFF have none.
pub(crate) const fn symbol_unicode(code: u32) -> Option<u32> {
    Some(match code {
        // 0x20–0x7E: the few mathematical ones among the ASCII-range characters.
        0x22 => 0x2200,
        0x24 => 0x2203,
        0x27 => 0x220B,
        0x2A => 0x2217,
        0x2D => 0x2212,
        0x40 => 0x2245,
        0x5C => 0x2234,
        0x5E => 0x22A5,
        0x7E => 0x223C,
        // 0x41–0x5A: Greek uppercase.
        0x41 => 0x0391,
        0x42 => 0x0392,
        0x43 => 0x03A7,
        0x44 => 0x0394,
        0x45 => 0x0395,
        0x46 => 0x03A6,
        0x47 => 0x0393,
        0x48 => 0x0397,
        0x49 => 0x0399,
        0x4A => 0x03D1,
        0x4B => 0x039A,
        0x4C => 0x039B,
        0x4D => 0x039C,
        0x4E => 0x039D,
        0x4F => 0x039F,
        0x50 => 0x03A0,
        0x51 => 0x0398,
        0x52 => 0x03A1,
        0x53 => 0x03A3,
        0x54 => 0x03A4,
        0x55 => 0x03A5,
        0x56 => 0x03C2,
        0x57 => 0x03A9,
        0x58 => 0x039E,
        0x59 => 0x03A8,
        0x5A => 0x0396,
        // 0x61–0x7A: Greek lowercase (0x6A is the phi symbol, 0x6D the mu).
        0x61 => 0x03B1,
        0x62 => 0x03B2,
        0x63 => 0x03C7,
        0x64 => 0x03B4,
        0x65 => 0x03B5,
        0x66 => 0x03C6,
        0x67 => 0x03B3,
        0x68 => 0x03B7,
        0x69 => 0x03B9,
        0x6A => 0x03D5,
        0x6B => 0x03BA,
        0x6C => 0x03BB,
        0x6D => 0x03BC,
        0x6E => 0x03BD,
        0x6F => 0x03BF,
        0x70 => 0x03C0,
        0x71 => 0x03B8,
        0x72 => 0x03C1,
        0x73 => 0x03C3,
        0x74 => 0x03C4,
        0x75 => 0x03C5,
        0x76 => 0x03D6,
        0x77 => 0x03C9,
        0x78 => 0x03BE,
        0x79 => 0x03C8,
        0x7A => 0x03B6,
        // 0xA0–0xAF: euro, Greek upsilon with hook, primes, math, suits and arrows.
        0xA0 => 0x20AC,
        0xA1 => 0x03D2,
        0xA2 => 0x2032,
        0xA3 => 0x2264,
        0xA4 => 0x2215,
        0xA5 => 0x221E,
        0xA6 => 0x0192,
        0xA7 => 0x2663,
        0xA8 => 0x2666,
        0xA9 => 0x2665,
        0xAA => 0x2660,
        0xAB => 0x2194,
        0xAC => 0x2190,
        0xAD => 0x2191,
        0xAE => 0x2192,
        0xAF => 0x2193,
        // 0xB0–0xBC: degree, plus-minus, double prime, math and ellipsis.
        0xB0 => 0x00B0,
        0xB1 => 0x00B1,
        0xB2 => 0x2033,
        0xB3 => 0x2265,
        0xB4 => 0x00D7,
        0xB5 => 0x221D,
        0xB6 => 0x2202,
        0xB7 => 0x2022,
        0xB8 => 0x00F7,
        0xB9 => 0x2260,
        0xBA => 0x2261,
        0xBB => 0x2248,
        0xBC => 0x2026,
        // 0xBD–0xBE: vertical and horizontal arrow extenders.
        0xBD => 0x23D0,
        0xBE => 0x23AF,
        0xBF => 0x21B5,
        // 0xC0–0xCF: letterlike symbols, set relations.
        0xC0 => 0x2135,
        0xC1 => 0x2111,
        0xC2 => 0x211C,
        0xC3 => 0x2118,
        0xC4 => 0x2297,
        0xC5 => 0x2295,
        0xC6 => 0x2205,
        0xC7 => 0x2229,
        0xC8 => 0x222A,
        0xC9 => 0x2283,
        0xCA => 0x2287,
        0xCB => 0x2284,
        0xCC => 0x2282,
        0xCD => 0x2286,
        0xCE => 0x2208,
        0xCF => 0x2209,
        // 0xD0–0xDF: angle, nabla, product, radical, not, ands, ors, double arrows.
        0xD0 => 0x2220,
        0xD1 => 0x2207,
        // 0xD2–0xD4: serif registered, copyright and trademark signs.
        0xD2 => 0x00AE,
        0xD3 => 0x00A9,
        0xD4 => 0x2122,
        0xD5 => 0x220F,
        0xD6 => 0x221A,
        0xD7 => 0x22C5,
        0xD8 => 0x00AC,
        0xD9 => 0x2227,
        0xDA => 0x2228,
        0xDB => 0x21D4,
        0xDC => 0x21D0,
        0xDD => 0x21D1,
        0xDE => 0x21D2,
        0xDF => 0x21D3,
        // 0xE0–0xF5: lozenge, angle brackets, summation, integral.
        0xE0 => 0x25CA,
        0xE1 => 0x2329,
        0xE5 => 0x2211,
        0xF1 => 0x232A,
        0xF2 => 0x222B,
        0xF3 => 0x2320,
        0xF5 => 0x2321,
        // 0xE2–0xE4: sans-serif registered, copyright and trademark signs.
        0xE2 => 0x00AE,
        0xE3 => 0x00A9,
        0xE4 => 0x2122,
        // 0xE6–0xEF, 0xF4, 0xF6–0xFE: the pieces tall parentheses, brackets, braces and integrals
        // are built from (Apple's Symbol mapping, `MAPPINGS/VENDORS/APPLE/SYMBOL.TXT`, gives them
        // the Unicode 3.2 bracket-piece characters U+239B–U+23AE).
        0xE6 => 0x239B,
        0xE7 => 0x239C,
        0xE8 => 0x239D,
        0xE9 => 0x23A1,
        0xEA => 0x23A2,
        0xEB => 0x23A3,
        0xEC => 0x23A7,
        0xED => 0x23A8,
        0xEE => 0x23A9,
        0xEF => 0x23AA,
        0xF4 => 0x23AE,
        0xF6 => 0x239E,
        0xF7 => 0x239F,
        0xF8 => 0x23A0,
        0xF9 => 0x23A4,
        0xFA => 0x23A5,
        0xFB => 0x23A6,
        0xFC => 0x23AB,
        0xFD => 0x23AC,
        0xFE => 0x23AD,
        _ => return None,
    })
}

/// Apple's Mac OS Symbol (which shares the Adobe layout) diverges from the Adobe table on a few
/// codes: it maps the fraction slash to U+2044 and the angle brackets to U+3008/U+3009 instead of
/// Adobe's U+2215/U+2329/U+232A. `symbol_font_draw` tries these alternatives after the Adobe
/// mapping when the installed face doesn't cover the Adobe character. The additional Adobe aliases
/// for 0x44/0x57/0x6D (U+2206/U+2126/U+00B5) are not Apple alternatives and are deliberately absent.
pub(crate) const fn symbol_unicode_alts(code: u32) -> &'static [u32] {
    match code {
        0xA4 => &[0x2044],
        0xE1 => &[0x3008],
        0xF1 => &[0x3009],
        _ => &[],
    }
}

/// The character the symbol font draws the code `code` at, when the installed `face` is that font:
/// its private-use code U+F000 + code, or, when the face has no private-use mapping (Apple's
/// "Symbol" maps its glyphs to real Unicode), the Adobe Symbol encoding's real character (then its
/// Apple alternative, then, for printable ASCII with no table entry — the `< = > ?` codes among
/// them — the ASCII character itself) when the face covers it.
pub(crate) fn symbol_font_draw(face: &FontFace, code: u32) -> Option<char> {
    let code = code & 0xFF;
    let pua = char::from_u32(0xF000 | code)?;
    if face.covers(pua) {
        return Some(pua);
    }
    // A Zapf Dingbats face that maps its glyphs to real Unicode draws the ZapfDingbats encoding's
    // character, when it covers it.
    if is_zapf_font(&face.family) {
        return zapf_unicode(code).and_then(char::from_u32).filter(|c| face.covers(*c));
    }
    // The table below is the Symbol font's encoding; Wingdings, Webdings and the like are not Symbol.
    if !face.family.eq_ignore_ascii_case("symbol") {
        return None;
    }
    if let Some(real) = symbol_unicode(code) {
        return std::iter::once(real).chain(symbol_unicode_alts(code).iter().copied()).filter_map(char::from_u32).find(|c| face.covers(*c));
    }
    // 0x20–0x7E with no table entry draw the ASCII character itself (the Symbol font's glyphs for
    // "< = > ?" etc. sit at their own ASCII codes, not at a remapped Unicode point).
    if (0x20..=0x7E).contains(&code) {
        let ascii = char::from_u32(code)?;
        if face.covers(ascii) {
            return Some(ascii);
        }
    }
    None
}

/// The character to draw bullet `c` with the installed symbol font `face`, when `font` names a
/// symbol font that `face` is (not a substitute) and it has the glyph.
pub(crate) fn symbol_font_char(face: &FontFace, c: &str, font: Option<&str>) -> Option<char> {
    let font = font?;
    if !is_symbol_font(font) || !face.family.eq_ignore_ascii_case(font) {
        return None;
    }
    let first = c.chars().next()?;
    let cp = first as u32;
    // Only symbol-font codes (low byte, or the U+F000 + code private-use form) take the mapping.
    // A bullet whose character is a plain Unicode codepoint (e.g. U+2022 •) draws its own glyph
    // when the face covers it, never a low-byte remap to an unrelated Symbol code.
    if (cp < 0x100 || (0xF000..=0xF0FF).contains(&cp))
        && let Some(c) = symbol_font_draw(face, cp & 0xFF)
    {
        return Some(c);
    }
    face.covers(first).then_some(first)
}

/// The character MT Extra text's `c` draws as when `face` is not MT Extra itself: its Unicode
/// equivalent ([`mt_extra_unicode`]). `None` (draw as is) when MT Extra is installed, and for codes
/// with no single character.
fn mt_extra_char(face: &FontFace, c: char) -> Option<char> {
    if is_mt_extra_font(&face.family) {
        return None;
    }
    mt_extra_unicode(c as u32)
}

/// The character that draws `c`, a character of text set in the symbol font `font` (Wingdings,
/// Symbol, Webdings…: its code, or U+F000 + its code), with `face`: the installed symbol font's own
/// glyph when `face` is that font, else a Unicode look-alike as bullets use. None when `font` is not
/// a symbol font or `c` is not a symbol code. MT Extra text (equation pictures) maps through
/// [`mt_extra_unicode`] instead. Metafile text takes this path.
pub fn symbol_char(face: &FontFace, font: &str, c: char) -> Option<char> {
    let code = c as u32;
    if is_mt_extra_font(font) {
        return mt_extra_char(face, c);
    }
    if !is_symbol_font(font) || !(code < 0x100 || (0xF000..=0xF0FF).contains(&code)) {
        return None;
    }
    let plain = char::from_u32(code & 0xFF)?;
    let s = plain.to_string();
    Some(symbol_font_char(face, &s, Some(font)).unwrap_or_else(|| map_symbol_bullet(&s, Some(font)).chars().next().unwrap_or('•')))
}

/// The text-layer character for `c` in a run whose font is Symbol: the Latin letters (0x41–0x5A,
/// 0x61–0x7A), which are Greek letters in the Adobe Symbol encoding, become their private-use form
/// U+F000 + code, as PowerPoint's PDF export writes them. Every other character is returned as is,
/// so one character maps to one character.
pub fn symbol_run_text_char(c: char) -> char {
    if c.is_ascii_alphabetic() { char::from_u32(0xF000 | c as u32).unwrap_or(c) } else { c }
}

/// The character the text layer of an exported document (PDF copy and search) carries for `c`, a
/// character of text set in `font`, when `font` is the Symbol font: codes whose Adobe Symbol
/// character is the same ASCII character (`=`, `+`, `(`, digits…) become that character and code
/// 0x2D the minus sign U+2212, whether stored as the code or as U+F000 + code. Every other
/// character is returned as is (PowerPoint's PDF export keeps the Greek letters and other Symbol
/// codes in their private-use form too). When `font` is exactly Wingdings (not Wingdings 2 or 3),
/// codes in [`WINGDINGS_TEXT`] become the character PowerPoint writes for them, as for bullets
/// (0x6C, the round dot, is U+26AB). Every other character, and every character of other fonts,
/// is returned as is. One character in, one character out.
pub fn symbol_text_char(font: &str, c: char) -> char {
    if font.trim().eq_ignore_ascii_case("wingdings") {
        return wingdings_text_char(c).unwrap_or(c);
    }
    if !font.trim().eq_ignore_ascii_case("symbol") {
        return c;
    }
    let cp = c as u32;
    let code = if (0xF000..=0xF0FF).contains(&cp) { cp & 0xFF } else { cp };
    if !(0x20..=0x7E).contains(&code) {
        return c;
    }
    if code == 0x2D {
        return symbol_unicode(code).and_then(char::from_u32).unwrap_or(c);
    }
    // 0x60 is the radical extender, a fragment glyph with no ASCII meaning.
    if symbol_unicode(code).is_none() && code != 0x60 { char::from_u32(code).unwrap_or(c) } else { c }
}

/// Whether bullet `c` in `font` is Wingdings 3's narrow arrowhead (code 0x7D pointing right, 0x7C
/// pointing left), which no Unicode look-alike matches: `Some(true)` for the right-pointing one.
/// PowerPoint draws it about 0.8 em tall and 0.4 em wide, a flat edge at the back.
pub(crate) fn wingdings3_triangle(c: &str, font: Option<&str>) -> Option<bool> {
    if !font?.to_ascii_lowercase().starts_with("wingdings 3") {
        return None;
    }
    let cp = c.chars().next()? as u32;
    if !(cp < 0x100 || (0xF000..=0xF0FF).contains(&cp)) {
        return None;
    }
    match cp & 0xff {
        0x7d => Some(true),
        0x7c => Some(false),
        _ => None,
    }
}

/// A symbol-font bullet drawn as a shape rather than a look-alike glyph, when its font is not
/// installed: no Unicode character matches PowerPoint's drawing closely enough.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum VectorBullet {
    /// Wingdings 3's narrow arrowhead ([`wingdings3_triangle`]): `right` points right.
    Triangle { right: bool },
    /// An axis-aligned square frame, `size` em across with a `frame` em thick border (filled
    /// when `frame` is at least half of `size`), its bottom edge on the baseline. Its left edge is
    /// `left` em right of the bullet's origin, or at the look-alike glyph's ink when `None`.
    Square { size: f64, frame: f64, left: Option<f64> },
    /// A filled circle `size` em across, its centre `centre` em above the baseline.
    Disc { size: f64, centre: f64 },
    /// Four filled diamonds meeting at the centre of an ink box `width` x `height` em, its left
    /// edge `left` em right of the bullet's origin and its bottom on the baseline.
    Diamonds { left: f64, width: f64, height: f64 },
    /// One filled diamond (a square rhombus) `size` em across and tall, its left corner `left` em
    /// right of the bullet's origin and its bottom corner `bottom` em above the baseline.
    Diamond { left: f64, size: f64, bottom: f64 },
    /// A filled arrow pointing right: a rectangle `body` em wide whose right end is a point, the
    /// whole `width` x `height` em, its left edge `left` em right of the bullet's origin and its
    /// bottom `bottom` em above the baseline.
    Pentagon { left: f64, width: f64, body: f64, height: f64, bottom: f64 },
    /// A right-pointing dart (the 3-D arrowhead): corners at the top and bottom left of a
    /// `width` x `height` em box, its tip at the middle of the right edge and its notch `notch` em
    /// in from the left on the middle line. The lower half is filled; the upper half is only its two
    /// outer edges, `stroke` em thick. The box's left edge is `left` em right of the bullet's origin,
    /// its bottom on the baseline.
    ArrowHead3d { left: f64, width: f64, height: f64, notch: f64, stroke: f64 },
    /// A filled triangle in its own `width` x `height` em box, its flat edge on the box's left and
    /// its apex at the middle of the right edge (or mirrored when `right` is false). The box's
    /// left edge is `left` em right of the bullet's origin, its bottom `bottom` em above the
    /// baseline.
    PlacedTriangle { left: f64, width: f64, height: f64, bottom: f64, right: bool },
    /// A filled horizontal bar `width` x `thickness` em, its left edge `left` em right of the
    /// bullet's origin and its bottom edge `bottom` em above the baseline.
    Bar { left: f64, width: f64, thickness: f64, bottom: f64 },
}

impl VectorBullet {
    /// The advance, in em, of the glyph this shape stands in for, when it differs from the
    /// look-alike's: Symbol's minus (0x2D) advances 0.549 em.
    pub(crate) fn advance(self) -> Option<f64> {
        match self {
            VectorBullet::Bar { .. } => Some(SYMBOL_MINUS_ADVANCE),
            _ => None,
        }
    }
}

/// The advance width, in em, of Symbol's minus (code 0x2D), as PowerPoint lays the bullet out.
const SYMBOL_MINUS_ADVANCE: f64 = 0.549;

/// Wingdings ornaments drawn as four diamonds (code, left, width, height in em), measured from
/// PowerPoint's PDF export: 0x76 is the four-diamond ornament (U+2756).
const WINGDINGS_DIAMONDS: &[(u32, f64, f64, f64)] = &[(0x76, 0.088, 0.718, 0.722)];

/// Wingdings 3-D arrowheads (code, left, width, height, notch, stroke in em), measured from
/// PowerPoint's PDF export: 0xD8 (U+27A2) spans 0.084..0.705 em from the bullet's origin and
/// 0.000..0.720 em above the baseline, its notch 0.289 em from the origin, the upper half outlined
/// about 0.025 em thick.
const WINGDINGS_ARROWHEADS: &[(u32, f64, f64, f64, f64, f64)] = &[(0xd8, 0.084, 0.621, 0.720, 0.205, 0.025)];

/// Webdings triangles (code, left, width, height, bottom in em), measured from PowerPoint's PDF
/// export: 0x34 is a small right-pointing isosceles triangle 0.312 x 0.617 em, its flat left edge
/// 0.371 em right of the bullet's origin and its bottom 0.012 em above the baseline (on it).
const WEBDINGS_TRIANGLES: &[(u32, f64, f64, f64, f64)] = &[(0x34, 0.371, 0.312, 0.617, 0.012)];

/// The shape bullet `c` in `font` is drawn as, if any: Wingdings 3's arrowheads, Wingdings 0xA8
/// (a hollow square, 0.718 em across, 0.072 em stroke), Wingdings 0x6E (a filled square, 0.573 em
/// across), Wingdings 0x6F and 0x70 (square rings 0.722 em across, 0.095 and 0.143 em frames, 0.086 em
/// right of the bullet's origin), Wingdings 0x6C (a disc 0.566 em across, centred 0.375 em above the baseline) and
/// Wingdings 2 0xA4 (a square ring, 0.728 em across, 0.192 em frame) and Wingdings 0x76 (four
/// diamonds, [`WINGDINGS_DIAMONDS`]), Wingdings 0x77 (one small diamond, 0.406 em across, 0.084 em
/// right of the origin, its bottom corner 0.145 em above the baseline) and Wingdings 3 0xB4 (a
/// pentagon arrow 0.705 x 0.375 em, its point starting 0.527 em in, 0.082 em right of the bullet's
/// origin and 0.170 em above the baseline) and Wingdings 0xD8 (a 3-D arrowhead,
/// [`WINGDINGS_ARROWHEADS`]), Webdings 0x34 (a small right triangle, [`WEBDINGS_TRIANGLES`])
/// and Symbol 0x2D (the minus sign, a thin bar 0.527 x 0.047 em, 0.011 em right of the
/// bullet's origin, its bottom 0.233 em above the baseline, advancing
/// [`SYMBOL_MINUS_ADVANCE`]), sizes as PowerPoint draws them.
pub(crate) fn vector_bullet(c: &str, font: Option<&str>) -> Option<VectorBullet> {
    if let Some(right) = wingdings3_triangle(c, font) {
        return Some(VectorBullet::Triangle { right });
    }
    let f = font?.trim().to_ascii_lowercase();
    let cp = c.chars().next()? as u32;
    if !(cp < 0x100 || (0xF000..=0xF0FF).contains(&cp)) {
        return None;
    }
    match (f.as_str(), cp & 0xff) {
        ("wingdings", 0xa8) => Some(VectorBullet::Square { size: 0.718, frame: 0.072, left: None }),
        ("wingdings", 0x6e) => Some(VectorBullet::Square { size: 0.573, frame: 0.573, left: None }),
        ("wingdings 2", 0xa4) => Some(VectorBullet::Square { size: 0.728, frame: 0.192, left: None }),
        ("wingdings", 0x6f) => Some(VectorBullet::Square { size: 0.722, frame: 0.095, left: Some(0.086) }),
        ("wingdings", 0x70) => Some(VectorBullet::Square { size: 0.722, frame: 0.143, left: Some(0.086) }),
        ("wingdings", 0x6c) => Some(VectorBullet::Disc { size: 0.566, centre: 0.375 }),
        ("wingdings", 0x77) => Some(VectorBullet::Diamond { left: 0.084, size: 0.406, bottom: 0.145 }),
        ("wingdings 3", 0xb4) => Some(VectorBullet::Pentagon { left: 0.082, width: 0.705, body: 0.527, height: 0.375, bottom: 0.170 }),
        ("symbol", 0x2d) => Some(VectorBullet::Bar { left: 0.011, width: 0.527, thickness: 0.047, bottom: 0.233 }),
        ("wingdings", code) => {
            WINGDINGS_DIAMONDS.iter().find(|d| d.0 == code).map(|&(_, left, width, height)| VectorBullet::Diamonds { left, width, height }).or_else(
                || {
                    WINGDINGS_ARROWHEADS.iter().find(|d| d.0 == code).map(|&(_, left, width, height, notch, stroke)| VectorBullet::ArrowHead3d {
                        left,
                        width,
                        height,
                        notch,
                        stroke,
                    })
                },
            )
        }
        ("webdings", code) => WEBDINGS_TRIANGLES.iter().find(|d| d.0 == code).map(|&(_, left, width, height, bottom)| VectorBullet::PlacedTriangle {
            left,
            width,
            height,
            bottom,
            right: true,
        }),
        _ => None,
    }
}

/// The advance width, in em, of Webdings' own glyph for bullet `c` in `font`, when `font` is
/// exactly Webdings and the code is one we measured from PowerPoint's PDF export (the embedded
/// font's widths): 0x34, the small right triangle, is 1.000 em. `None` otherwise. The code is the
/// character's low byte, for both the plain and the private-use (U+F0xx) forms.
pub fn webdings_advance(font: Option<&str>, c: &str) -> Option<f64> {
    if !font?.trim().eq_ignore_ascii_case("webdings") {
        return None;
    }
    let cp = c.chars().next()? as u32;
    if !(cp < 0x100 || (0xF000..=0xF0FF).contains(&cp)) {
        return None;
    }
    match cp & 0xff {
        0x34 => Some(1.0),
        _ => None,
    }
}

/// The advance width, in em, of the Symbol font's own glyph for `c` (a Symbol code, plain or
/// U+F0xx), measured from PowerPoint's PDF export. The code is the character's low byte, for both
/// plain and private-use forms. `None` for other fonts, unsupported characters, or unmeasured codes.
pub fn symbol_advance(font: Option<&str>, c: &str) -> Option<f64> {
    if !font?.trim().eq_ignore_ascii_case("symbol") {
        return None;
    }
    let cp = c.chars().next()? as u32;
    if !(cp < 0x100 || (0xF000..=0xF0FF).contains(&cp)) {
        return None;
    }
    match cp & 0xff {
        0x2a => Some(0.500),
        0x2c | 0x2e => Some(0.250),
        0x2f => Some(0.278),
        0x30..=0x35 | 0x39 => Some(0.500),
        0x3c | 0x3e | 0x40 => Some(0.549),
        0x41 | 0x4b => Some(0.722),
        0x44 => Some(0.612),
        0x47 => Some(0.603),
        0x4c | 0x77 | 0x79 => Some(0.686),
        0x53 => Some(0.592),
        0x54 => Some(0.611),
        0x57 => Some(0.768),
        0x59 => Some(0.795),
        0x5b | 0x5d => Some(0.333),
        0x61 => Some(0.631),
        0x62 | 0x63 | 0x6b | 0x6c | 0x70 | 0x72 | 0x7e | 0xa3 | 0xb1 | 0xb3 | 0xb4 | 0xb9 | 0xba | 0xbb | 0xd6 => Some(0.549),
        0x64 | 0xb6 => Some(0.494),
        0x65 | 0x74 => Some(0.439),
        0x66 => Some(0.521),
        0x67 => Some(0.411),
        0x68 | 0x6a | 0x73 | 0xad | 0xaf => Some(0.603),
        0x6d => Some(0.576),
        0x6e | 0x71 => Some(0.521),
        0x78 => Some(0.493),
        0x7b | 0x7d => Some(0.480),
        0xa2 => Some(0.247),
        0xa5 | 0xb5 | 0xd1 | 0xe5 => Some(0.713),
        0xa8 => Some(0.753),
        0xab | 0xdb => Some(1.042),
        0xb0 => Some(0.400),
        0xd7 => Some(0.250),
        0xde => Some(0.987),
        0xe6..=0xe9 | 0xf6..=0xf9 => Some(0.384),
        0xf2 => Some(0.274),
        _ => None,
    }
}

/// Wingdings bullet codes and the character PowerPoint's Export to PDF writes for each in its
/// text layer (measured from its PDFs: the first character of each bullet line).
const WINGDINGS_TEXT: &[(u32, char)] =
    &[(0x6c, '\u{26AB}'), (0x6e, '\u{25FC}'), (0x71, '\u{2751}'), (0x76, '\u{2756}'), (0xa7, '\u{25AA}'), (0xd8, '\u{27A2}'), (0xfc, '\u{2713}')];

/// The text a bullet `c` in `font` stands for in exported text (PDF search, selection and copy),
/// when `font` is exactly Wingdings and the code is in [`WINGDINGS_TEXT`]: the same character
/// whether the bullet is drawn with Wingdings, a look-alike or a shape. The code is the
/// character's low byte, for both the plain and the private-use (U+F0xx) forms.
pub(crate) fn wingdings_text(c: &str, font: Option<&str>) -> Option<String> {
    if !font?.trim().eq_ignore_ascii_case("wingdings") {
        return None;
    }
    let mut chars = c.chars();
    let first = chars.next()?;
    if chars.next().is_some() {
        return None;
    }
    wingdings_text_char(first).map(|w| w.to_string())
}

/// The [`WINGDINGS_TEXT`] character for Wingdings character `c` (its code is the low byte, for
/// both the plain and the private-use U+F0xx forms), if the code is in the table.
fn wingdings_text_char(c: char) -> Option<char> {
    let cp = c as u32;
    if !(cp < 0x100 || (0xF000..=0xF0FF).contains(&cp)) {
        return None;
    }
    WINGDINGS_TEXT.iter().find(|w| w.0 == cp & 0xff).map(|w| w.1)
}

/// The advance width, in em, of Wingdings' own glyph for bullet `c` in `font`, when `font` is
/// exactly Wingdings (not Wingdings 2 or 3, whose glyphs differ) and the code is one we measured
/// from PowerPoint's PDF export (the embedded font's `/W` array). `None` otherwise: the bullet is
/// then measured from the glyph we draw. The code is the character's low byte, for both the plain
/// (U+0020–U+00FF) and the private-use (U+F020–U+F0FF) forms.
pub fn wingdings_advance(font: Option<&str>, c: &str) -> Option<f64> {
    if !font?.trim().eq_ignore_ascii_case("wingdings") {
        return None;
    }
    let cp = c.chars().next()? as u32;
    if !(cp < 0x100 || (0xF000..=0xF0FF).contains(&cp)) {
        return None;
    }
    Some(match cp & 0xff {
        0x6c | 0x6e => 0.747,
        0x71 | 0x76 | 0x6f | 0x70 | 0xac | 0xae | 0xdc | 0xde | 0xa8 | 0xa4 | 0xb2 | 0xe9 | 0xea => 0.891,
        0x77 => 0.578,
        0xa7 | 0x9f => 0.458,
        0xd8 => 0.794,
        0xdf | 0xe0 => 0.979,
        0xfc => 0.786,
        0xf3 | 0x78 => 1.060,
        0xe7 | 0xe8 => 1.067,
        0x75 => 0.986,
        0xe4 | 0xe6 => 0.776,
        0x53 => 0.650,
        0x4a => 0.843,
        0x42 => 0.793,
        0x43 | 0x44 => 0.674,
        0x2b => 1.132,
        0x2d => 1.171,
        _ => return None,
    })
}

/// The standard Unicode equivalent of each Wingdings code 0x20-0xFF (index = code - 0x20), the
/// Wingdings compatibility characters Unicode 7.0 and 13.0 added; 0 where there is none (space,
/// 0x7F, 0xFF). Bullets draw these when no measured mapping applies.
const WINGDINGS_UNICODE: [u32; 224] = [
    0, 0x1F589, 0x02702, 0x02701, 0x1F453, 0x1F56D, 0x1F56E, 0x1F56F, 0x1F57F, 0x02706, 0x1F582, 0x1F583, 0x1F4EA, 0x1F4EB, 0x1F4EC, 0x1F4ED,
    0x1F5C0, 0x1F5C1, 0x1F5CE, 0x1F5CF, 0x1F5D0, 0x1F5C4, 0x023F3, 0x1F5AE, 0x1F5B0, 0x1F5B2, 0x1F5B3, 0x1F5B4, 0x1F5AB, 0x1F5AC, 0x02707, 0x0270D,
    0x1F58E, 0x0270C, 0x1F58F, 0x1F44D, 0x1F44E, 0x0261C, 0x0261E, 0x0261D, 0x1F597, 0x1F590, 0x0263A, 0x1F610, 0x02639, 0x1F4A3, 0x1F571, 0x1F3F3,
    0x1F3F1, 0x02708, 0x0263C, 0x1F322, 0x02744, 0x1F546, 0x0271E, 0x1F548, 0x02720, 0x02721, 0x0262A, 0x0262F, 0x1F549, 0x02638, 0x02648, 0x02649,
    0x0264A, 0x0264B, 0x0264C, 0x0264D, 0x0264E, 0x0264F, 0x02650, 0x02651, 0x02652, 0x02653, 0x1F670, 0x1F675, 0x026AB, 0x1F53E, 0x025FC, 0x1F78F,
    0x1F790, 0x02751, 0x02752, 0x1F79F, 0x029EB, 0x025C6, 0x02756, 0x1F799, 0x02327, 0x02BB9, 0x02318, 0x1F3F5, 0x1F3F6, 0x1F676, 0x1F677, 0,
    0x1F10B, 0x02780, 0x02781, 0x02782, 0x02783, 0x02784, 0x02785, 0x02786, 0x02787, 0x02788, 0x02789, 0x1F10C, 0x0278A, 0x0278B, 0x0278C, 0x0278D,
    0x0278E, 0x0278F, 0x02790, 0x02791, 0x02792, 0x02793, 0x1F662, 0x1F660, 0x1F661, 0x1F663, 0x1F65E, 0x1F65C, 0x1F65D, 0x1F65F, 0x02219, 0x02022,
    0x02B1D, 0x02B58, 0x1F786, 0x1F788, 0x1F78A, 0x1F78B, 0x1F53F, 0x025AA, 0x1F78E, 0x1F7C1, 0x1F7C5, 0x02605, 0x1F7CB, 0x1F7CF, 0x1F7D3, 0x1F7D1,
    0x02BD0, 0x02316, 0x02BCE, 0x02BCF, 0x02BD1, 0x0272A, 0x02730, 0x1F550, 0x1F551, 0x1F552, 0x1F553, 0x1F554, 0x1F555, 0x1F556, 0x1F557, 0x1F558,
    0x1F559, 0x1F55A, 0x1F55B, 0x02BB0, 0x02BB1, 0x02BB2, 0x02BB3, 0x02BB4, 0x02BB5, 0x02BB6, 0x02BB7, 0x1F66A, 0x1F66B, 0x1F655, 0x1F654, 0x1F657,
    0x1F656, 0x1F650, 0x1F651, 0x1F652, 0x1F653, 0x0232B, 0x02326, 0x02B98, 0x02B9A, 0x02B99, 0x02B9B, 0x02B88, 0x02B8A, 0x02B89, 0x02B8B, 0x1F868,
    0x1F86A, 0x1F869, 0x1F86B, 0x1F86C, 0x1F86D, 0x1F86F, 0x1F86E, 0x1F878, 0x1F87A, 0x1F879, 0x1F87B, 0x1F87C, 0x1F87D, 0x1F87F, 0x1F87E, 0x021E6,
    0x021E8, 0x021E7, 0x021E9, 0x02B04, 0x021F3, 0x02B01, 0x02B00, 0x02B03, 0x02B02, 0x1F8AC, 0x1F8AD, 0x1F5F6, 0x02713, 0x1F5F7, 0x1F5F9, 0,
];

/// The [`WINGDINGS_UNICODE`] character for Wingdings code `code`, if it has one.
fn wingdings_unicode(code: u32) -> Option<char> {
    let i = usize::try_from(code.checked_sub(0x20)?).ok()?;
    WINGDINGS_UNICODE.get(i).copied().filter(|&u| u != 0).and_then(char::from_u32)
}

/// The Unicode bullet for a symbol-font bullet character (Wingdings, Symbol, Zapf Dingbats, Marlett), or the character.
pub fn map_symbol_bullet(c: &str, font: Option<&str>) -> String {
    let f = font.unwrap_or("").to_ascii_lowercase();
    let first = c.chars().next().unwrap_or('•');
    if f == "symbol" {
        let code = (first as u32) & 0xff;
        let mapped = symbol_unicode(code).or_else(|| (0x20..=0x7e).contains(&code).then_some(code));
        return mapped.and_then(char::from_u32).unwrap_or('•').to_string();
    }
    if is_zapf_font(&f) {
        return zapf_unicode((first as u32) & 0xff).and_then(char::from_u32).unwrap_or('•').to_string();
    }
    // Marlett codes with no look-alike keep today's behaviour below (drawn as themselves).
    if is_marlett_font(&f)
        && let Some(m) = marlett_unicode((first as u32) & 0xff).and_then(char::from_u32)
    {
        return m.to_string();
    }
    if f.starts_with("webdings") {
        let m = match (first as u32) & 0xff {
            0x6e => '●',
            0x67 => '■',
            0x61 => '✓',
            0x72 => '✕',
            0x33 => '◀',
            0x34 => '▶',
            0x35 => '▲',
            0x36 => '▼',
            _ => '•',
        };
        return m.to_string();
    }
    // Only the legacy symbol fonts: "Noto Sans Symbols" and the like are Unicode fonts whose
    // characters (❑ ❖) are drawn as they are. Private-use codes are mapped only when no font is named.
    if f.contains("wingdings") || (font.is_none() && ('\u{f000}'..='\u{f0ff}').contains(&first)) {
        let code = (first as u32) & 0xff;
        // Wingdings 2 and 3 put different shapes at the same codes.
        if f.starts_with("wingdings 2") {
            let m = match code {
                0x75 => '\u{2776}',
                0x76 => '\u{2777}',
                0x77 => '\u{2778}',
                0xd2 => '\u{2718}',
                0x97 | 0x98 => '●',
                0x9e..=0xa1 => '■',
                0xa4 => '\u{25A3}',
                0xa2..=0xa5 => '◆',
                0xea..=0xf3 => '★',
                // Measured from PowerPoint's PDF export.
                0xae => '\u{25C8}',
                0xbe => '\u{25A0}',
                0xbf => '\u{25C6}',
                0xb7..=0xbf => '○',
                0x50 => '✓',
                _ => '•',
            };
            return m.to_string();
        }
        if f.starts_with("wingdings 3") {
            let m = match code {
                0x7d | 0x75 => '►',
                0x7c | 0x74 => '◄',
                0x70 => '▲',
                0x71 => '▼',
                0xc6 | 0xc7 => '➔',
                _ => '▶',
            };
            return m.to_string();
        }
        let m = match code {
            0xf0 if f.contains("wingdings") => '⇨',
            0xa7 => '▪',
            0xd8 => '➢',
            0xfc => '✓',
            0x76 => '❖',
            0x77 => '\u{2B25}',
            0x71 => '❑',
            0x6e => '■',
            0x6c => '●',
            0xa8 => '\u{25FB}',
            0xb7 => '•',
            0x2d => '\u{1F4EB}',
            0x74 => '\u{29EB}',
            0x75 => '\u{25C6}',
            0xe0 => '\u{2192}',
            0xe8 => '\u{2794}',
            0xac => '\u{2736}',
            0x6f | 0x70 => '\u{25A1}',
            _ => wingdings_unicode(code).unwrap_or('•'),
        };
        return m.to_string();
    }
    // PowerPoint draws only the first character of a longer `buChar` ("••" draws one dot).
    c.graphemes(true).next().unwrap_or("•").to_string()
}

/// The text a symbol-font bullet `c` in `font` stands for in exported text (PDF search, selection
/// and copy). A Wingdings code in [`WINGDINGS_TEXT`] gives its measured character. Otherwise, when
/// the bullet font is Wingdings, Wingdings 2/3, Webdings or Monotype Sorts, or any font whose
/// charset is SYMBOL_CHARSET (2), a single code U+0020–U+00FF or U+F020–U+F0FF is written as the
/// private-use character U+F000 + code, as PowerPoint's Export to PDF does (measured from its PDFs).
/// The Symbol font does the same (its diamond 0xA8 copies as U+F0A8, nabla 0xD1 as U+F0D1, measured
/// from PowerPoint's PDFs), except the round bullet 0xB7, which keeps its own mapping (U+2022),
/// and the minus 0x2D, which PowerPoint writes as U+2212.
/// Zapf Dingbats keeps its own mappings: `None` for it, for Symbol 0xB7, and for text fonts.
pub(crate) fn symbol_bullet_text(c: &str, font: Option<&str>, charset: Option<i8>) -> Option<String> {
    if let Some(t) = wingdings_text(c, font) {
        return Some(t);
    }
    let name = font.map(|f| f.trim().to_ascii_lowercase()).unwrap_or_default();
    if name.replace(' ', "").contains("zapfdingbats") {
        return None;
    }
    let symbol = name == "symbol";
    let named = symbol || matches!(name.as_str(), "wingdings" | "wingdings 2" | "wingdings 3" | "webdings" | "monotype sorts");
    if !named && charset != Some(2) {
        return None;
    }
    let mut chars = c.chars();
    let cp = chars.next()? as u32;
    if chars.next().is_some() || !((0x20..=0xFF).contains(&cp) || (0xF020..=0xF0FF).contains(&cp)) {
        return None;
    }
    if symbol && cp & 0xFF == 0xB7 {
        return None;
    }
    if symbol && cp & 0xFF == 0x2D {
        return Some('\u{2212}'.to_string());
    }
    char::from_u32(0xF000 | (cp & 0xFF)).map(String::from)
}

/// Is `family` Design Science's "MT Extra", the font Equation Editor 3.0 and MathType previews set
/// their embellishments (vector arrows, hats), ellipses and a few math letters in?
pub fn is_mt_extra_font(family: &str) -> bool {
    family.trim().eq_ignore_ascii_case("mt extra")
}

/// The Unicode character for MT Extra code `code` (0x00–0xFF, or U+F000 + code), when the code is a
/// single character: the embellishments are the combining marks (0x72, the vector arrow over a
/// letter, is U+20D7). `None` for unlisted codes and for the brace pieces, the brace extender and
/// the arrow extender (0x31–0x34, 0x36–0x38, 0x75), which only draw as parts. Table: the Mozilla
/// MathML project's "MathType Extra Font" encoding (the glyph set shipped with Windows).
pub fn mt_extra_unicode(code: u32) -> Option<char> {
    let code = match code {
        0..=0xFF => code,
        0xF000..=0xF0FF => code - 0xF000,
        _ => return None,
    };
    Some(match code {
        0x20 => ' ',
        0x23 => '\u{0300}',
        0x24 => '\u{0302}',
        0x25 => '\u{0303}',
        0x26 => '\u{0307}',
        0x3C => '\u{25C3}',
        0x3E => '\u{25B9}',
        0x43 => '\u{2210}',
        0x44 => '\u{019B}',
        0x49 => '\u{2229}',
        0x4B => '\u{2026}',
        0x4C => '\u{22EF}',
        0x4D => '\u{22EE}',
        0x4E => '\u{22F0}',
        0x4F => '\u{22F1}',
        0x51 => '\u{2235}',
        0x55 => '\u{222A}',
        0x60 => '\u{2035}',
        0x61 => '\u{21A6}',
        0x62 => '\u{2195}',
        0x63 => '\u{21D5}',
        0x66 => '\u{227B}',
        0x68 => '\u{210F}',
        0x6C => '\u{2113}',
        0x6D => '\u{2213}',
        0x6F => '\u{2218}',
        0x70 => '\u{227A}',
        0x72 => '\u{20D7}',
        0x73 => '\u{20D6}',
        0x74 => '\u{20E1}',
        0x76 => '\u{20D1}',
        0x77 => '\u{20D0}',
        0x7B => '\u{FE36}',
        0x7D => '\u{FE38}',
        _ => return None,
    })
}

#[cfg(test)]
mod run_text_tests {
    use super::symbol_run_text_char;

    #[test]
    fn latin_letters_become_private_use_others_stay() {
        assert_eq!(symbol_run_text_char('g'), '\u{F067}');
        assert_eq!(symbol_run_text_char('D'), '\u{F044}');
        assert_eq!(symbol_run_text_char('\u{F067}'), '\u{F067}');
        assert_eq!(symbol_run_text_char('1'), '1');
        assert_eq!(symbol_run_text_char(' '), ' ');
        assert_eq!(symbol_run_text_char('é'), 'é');
    }
}
