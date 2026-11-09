//! PowerPoint 2000+ paragraph extensions ([MS-PPT] `StyleTextProp9Atom`): auto-numbering of
//! bulleted paragraphs. They live in a programmable binary tag named `___PPT9` of a shape's client
//! data (or client text box): `ShapeProgTagsContainer` > `ShapeProgBinaryTagContainer` >
//! `BinaryTagDataBlob` > `StyleTextProp9Atom`.

use crate::doc::rt;
use crate::record::{Cursor, Rec, Records};

const PROG_TAGS: u16 = 0x1388;
const PROG_BINARY_TAG: u16 = 0x138A;
const BINARY_TAG_DATA: u16 = 0x138B;
const STYLE_TEXT_PROP9: u16 = 0x0FAC;
/// At most this many entries are read from one atom (each is at least 12 bytes).
const MAX_ENTRIES: usize = 4096;

/// The numbering part of one `TextPFException9`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pf9 {
    /// `fBulletHasAutoNumber`.
    pub has_auto_number: Option<bool>,
    /// `bulletAutoNumberScheme`: (`TextAutoNumberSchemeEnum`, start number).
    pub scheme: Option<(u16, i16)>,
}

impl Pf9 {
    /// The DrawingML auto-number scheme and start value, when the paragraph is auto-numbered.
    pub fn auto_number(&self) -> Option<(&'static str, u32)> {
        if self.has_auto_number != Some(true) {
            return None;
        }
        let (scheme, start) = self.scheme.unwrap_or((3, 1));
        Some((scheme_name(scheme), u32::try_from(start).unwrap_or(1).max(1)))
    }
}

/// `TextAutoNumberSchemeEnum` to `ST_TextAutonumberScheme`. Values from 16 on (East Asian and
/// circled numbering) are read as `arabicPeriod` for now.
pub fn scheme_name(scheme: u16) -> &'static str {
    match scheme {
        0 => "alphaLcPeriod",
        1 => "alphaUcPeriod",
        2 => "arabicParenR",
        4 => "romanLcParenBoth",
        5 => "romanLcParenR",
        6 => "romanLcPeriod",
        7 => "romanUcPeriod",
        8 => "alphaLcParenBoth",
        9 => "alphaLcParenR",
        10 => "alphaUcParenBoth",
        11 => "alphaUcParenR",
        12 => "arabicParenBoth",
        13 => "arabicPlain",
        14 => "romanUcParenBoth",
        15 => "romanUcParenR",
        _ => "arabicPeriod",
    }
}

/// The `StyleTextProp9` entries of the `___PPT9` tag found in `client` (a client data or client
/// text box container), one per paragraph run of the shape's text. Empty when there is none.
pub fn style_text_prop9(client: &Rec) -> Vec<Pf9> {
    for tags in client.children_of(PROG_TAGS) {
        for tag in tags.children_of(PROG_BINARY_TAG) {
            let named = tag.children_of(rt::CSTRING).any(|n| n.instance == 0 && is_ppt9(n.data));
            if !named {
                continue;
            }
            let Some(blob) = tag.child(BINARY_TAG_DATA) else { continue };
            // The blob is an atom whose body is itself a record sequence.
            if let Some(a) = Records::new(blob.data).find(|r| r.kind == STYLE_TEXT_PROP9) {
                return entries(a.data);
            }
        }
    }
    vec![]
}

fn is_ppt9(data: &[u8]) -> bool {
    let units: Vec<u16> = data.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).take_while(|&u| u != 0).take(16).collect();
    String::from_utf16_lossy(&units) == "___PPT9"
}

/// Reads entries until the data ends; a truncated or unreadable entry ends the walk.
fn entries(data: &[u8]) -> Vec<Pf9> {
    let mut c = Cursor::new(data);
    let mut out = vec![];
    while c.at < data.len() && out.len() < MAX_ENTRIES {
        let Some(e) = entry(&mut c) else { break };
        out.push(e);
    }
    out
}

fn bit(m: u32, b: u32) -> bool {
    m & (1 << b) != 0
}

fn skip(c: &mut Cursor, n: usize) -> Option<()> {
    let end = c.at.checked_add(n)?;
    if end > c.b.len() {
        return None;
    }
    c.at = end;
    Some(())
}

fn entry(c: &mut Cursor) -> Option<Pf9> {
    // TextPFException9.
    let pf = c.u32()?;
    let mut e = Pf9::default();
    if bit(pf, 23) {
        c.i16()?; // bulletBlipRef: picture bullets are not imported yet.
    }
    if bit(pf, 25) {
        e.has_auto_number = Some(c.u16()? == 1);
    }
    if bit(pf, 24) {
        let scheme = c.u16()?;
        let start = c.i16()?;
        e.scheme = Some((scheme, start));
    }
    // TextCFException9: only the pp10ext field (bit 20) has a known length.
    let cf = c.u32()?;
    if cf & !(1 << 20) != 0 {
        return None;
    }
    if bit(cf, 20) {
        skip(c, 4)?;
    }
    // TextSIException.
    let si = c.u32()?;
    const KNOWN: u32 = 0b10_0110_0111; // bits 0, 1, 2, 5, 6, 9
    if si & !KNOWN != 0 {
        return None;
    }
    for b in [0, 1, 2] {
        if bit(si, b) {
            skip(c, 2)?;
        }
    }
    if bit(si, 6) {
        skip(c, 2)?;
    }
    if bit(si, 5) {
        skip(c, 4)?;
    }
    if bit(si, 9) {
        let n = c.u32()? as usize;
        skip(c, n.checked_mul(4)?)?;
    }
    Some(e)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn reads_si_fields_and_stops_at_unknown_masks() {
        let mut d = vec![];
        // Entry 1: auto-number, CF pp10ext, SI lang + smart tags (1).
        d.extend_from_slice(&(1u32 << 25).to_le_bytes());
        d.extend_from_slice(&1u16.to_le_bytes());
        d.extend_from_slice(&(1u32 << 20).to_le_bytes());
        d.extend_from_slice(&[0; 4]);
        d.extend_from_slice(&((1u32 << 1) | (1 << 9)).to_le_bytes());
        d.extend_from_slice(&[0; 2]);
        d.extend_from_slice(&1u32.to_le_bytes());
        d.extend_from_slice(&[0; 4]);
        // Entry 2: an unknown CF mask bit ends the walk.
        d.extend_from_slice(&0u32.to_le_bytes());
        d.extend_from_slice(&1u32.to_le_bytes());
        d.extend_from_slice(&0u32.to_le_bytes());
        let e = entries(&d);
        assert_eq!(e, vec![Pf9 { has_auto_number: Some(true), scheme: None }]);
        assert_eq!(e[0].auto_number(), Some(("arabicPeriod", 1)));
    }

    #[test]
    fn start_below_one_clamps_and_high_schemes_fall_back() {
        let e = Pf9 { has_auto_number: Some(true), scheme: Some((20, -3)) };
        assert_eq!(e.auto_number(), Some(("arabicPeriod", 1)));
        assert_eq!(Pf9 { has_auto_number: Some(false), scheme: Some((1, 2)) }.auto_number(), None);
        // A huge smart-tag count does not overflow or allocate.
        let mut d = vec![0u8; 8];
        d.extend_from_slice(&(1u32 << 9).to_le_bytes());
        d.extend_from_slice(&u32::MAX.to_le_bytes());
        assert!(entries(&d).is_empty());
    }
}
