//! PowerPoint 2000+ paragraph extensions ([MS-PPT] `TextPFException9`): auto-numbering and
//! picture bullets of bulleted paragraphs. They live in programmable binary tags named `___PPT9`:
//!
//! - per shape, in its client data (or client text box): `ShapeProgTagsContainer` >
//!   `ShapeProgBinaryTagContainer` > `BinaryTagDataBlob` > `StyleTextProp9Atom`, one entry per
//!   paragraph run;
//! - per document, in `DocInfoListContainer` > `DocProgTagsContainer` >
//!   `DocProgBinaryTagContainer` > `BinaryTagDataBlob`: the masters' `TextMasterStyle9Atom`s
//!   (numbering of each text type and level, inherited by paragraphs whose shape entry leaves a
//!   field unset), the `BlipCollection9Container` that `bulletBlipRef` indexes for picture bullets,
//!   and the `OutlineTextProps9Container`s holding the `StyleTextProp9Atom` of text kept in a
//!   slide's (or master's) slide list, keyed by slide id and text block index;
//! - per master, in the main (or title, notes) master's own `ProgTags`: that master's
//!   `TextMasterStyle9Atom`s, which win over the document's for the text types they cover.

use std::collections::HashMap;

use crate::doc::rt;
use crate::record::{Cursor, Rec, Records};

const PROG_TAGS: u16 = 0x1388;
const PROG_BINARY_TAG: u16 = 0x138A;
const BINARY_TAG_DATA: u16 = 0x138B;
const STYLE_TEXT_PROP9: u16 = 0x0FAC;
const TEXT_MASTER_STYLE9: u16 = 0x0FAD;
const BLIP_COLLECTION9: u16 = 0x07F8;
const BLIP_ENTITY9: u16 = 0x07F9;
const OUTLINE_TEXT_PROPS9: u16 = 0x0FAE;
const OUTLINE_TEXT_PROPS_HEADER_EX: u16 = 0x0FAF;
/// At most this many entries are read from one atom (each is at least 12 bytes).
const MAX_ENTRIES: usize = 4096;

/// The numbering part of one `TextPFException9`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pf9 {
    /// `fBulletHasAutoNumber`.
    pub has_auto_number: Option<bool>,
    /// `bulletAutoNumberScheme`: (`TextAutoNumberSchemeEnum`, start number).
    pub scheme: Option<(u16, i16)>,
    /// `bulletBlipRef`: index into the document's picture bullet collection; -1 is none.
    pub blip: Option<i16>,
}

impl Pf9 {
    /// This entry with its unset fields taken from `base`.
    pub fn or(self, base: Pf9) -> Pf9 {
        Pf9 { has_auto_number: self.has_auto_number.or(base.has_auto_number), scheme: self.scheme.or(base.scheme), blip: self.blip.or(base.blip) }
    }

    /// The picture bullet's index in the document's collection, when one is set.
    pub fn blip_index(&self) -> Option<usize> {
        self.blip.and_then(|b| usize::try_from(b).ok())
    }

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
    // The blob is an atom whose body is itself a record sequence.
    ppt9_blobs(client).find_map(|blob| Records::new(blob).find(|r| r.kind == STYLE_TEXT_PROP9)).map(|a| entries(a.data)).unwrap_or_default()
}

/// The `BinaryTagData` bodies of the "___PPT9" tags in `holder`'s own `ProgTags` containers.
fn ppt9_blobs<'a>(holder: &Rec<'a>) -> impl Iterator<Item = &'a [u8]> {
    prog_tag_blobs(holder, "___PPT9")
}

/// The `BinaryTagData` bodies of the programmable binary tags named `name` in `holder`'s own
/// `ProgTags` containers.
pub fn prog_tag_blobs<'a>(holder: &Rec<'a>, name: &'static str) -> impl Iterator<Item = &'a [u8]> {
    holder
        .children()
        .filter(|r| r.kind == PROG_TAGS)
        .flat_map(|tags| tags.children().filter(|r| r.kind == PROG_BINARY_TAG))
        .filter(move |tag| tag.children_of(rt::CSTRING).any(|n| n.instance == 0 && cstring_is(n.data, name)))
        .filter_map(|tag| tag.child(BINARY_TAG_DATA))
        .map(|blob| blob.data)
}

/// The document's `___PPT10` tag ([MS-PPT] `PP10DocBinaryTagExtension`): the `BinaryTagData` body
/// of the tag named `___PPT10` in the `DocProgTagsContainer` of the document's list.
pub fn doc_ppt10_blob<'a>(document: &Rec<'a>) -> Option<&'a [u8]> {
    prog_tag_blobs(document, "___PPT10").next().or_else(|| document.children_of(rt::LIST).find_map(|list| prog_tag_blobs(&list, "___PPT10").next()))
}

/// `TextMasterStyle9Atom` levels by text type (record instance), as one master's (or the
/// document's) "___PPT9" tag holds them.
#[derive(Clone, Debug, Default)]
pub struct MasterPp9 {
    masters: Vec<(u16, Vec<Pf9>)>,
}

impl MasterPp9 {
    /// The PF9 for `text_type` at indent `level`, else that type's first level; `None` when there
    /// is no style for `text_type`.
    fn level(&self, text_type: u32, level: u8) -> Option<Pf9> {
        let (_, levels) = self.masters.iter().find(|(t, _)| u32::from(*t) == text_type)?;
        Some(levels.get(usize::from(level)).or_else(|| levels.first()).copied().unwrap_or_default())
    }

    fn add(&mut self, r: &Rec) {
        if !self.masters.iter().any(|(t, _)| *t == r.instance) {
            self.masters.push((r.instance, master_levels(r.data, r.instance)));
        }
    }

    pub fn is_empty(&self) -> bool {
        self.masters.is_empty()
    }
}

/// The `TextMasterStyle9Atom`s of a main, title or notes master's own "___PPT9" tag
/// ([MS-PPT] `PP9MasterBinaryTagExtension`), where PowerPoint 2000-2003 writes them.
pub fn master_ppt9(master: &Rec) -> MasterPp9 {
    let mut out = MasterPp9::default();
    if let Some(blob) = ppt9_blobs(master).next() {
        for r in Records::new(blob).filter(|r| r.kind == TEXT_MASTER_STYLE9) {
            out.add(&r);
        }
    }
    out
}

/// The document-level `___PPT9` data: master numbering by text type and picture bullets.
#[derive(Default)]
pub struct DocPp9<'a> {
    /// `TextMasterStyle9Atom` levels by text type, used where a master's own tag has none.
    masters: MasterPp9,
    /// The `BlipEntityAtom` BLIP records, in order; `None` for an entity that can't be read.
    pub blips: Vec<Option<Rec<'a>>>,
    /// `OutlineTextProps9Container` entries: the `StyleTextProp9` entries of slide-list text
    /// block (`OutlineTextPropsHeaderExAtom` `slideIdRef`, `rh.recInstance`).
    outline: HashMap<(u32, u16), Vec<Pf9>>,
}

impl DocPp9<'_> {
    /// The document tag's PF9 for `text_type` at indent `level`, else that type's first level.
    pub fn master(&self, text_type: u32, level: u8) -> Pf9 {
        self.masters.level(text_type, level).unwrap_or_default()
    }

    /// The PF9 for `text_type` at `level` from `own` (the master's tag), else from the document's.
    pub fn master_in(&self, own: &MasterPp9, text_type: u32, level: u8) -> Pf9 {
        own.level(text_type, level).unwrap_or_else(|| self.master(text_type, level))
    }

    /// The `StyleTextProp9` entries of text block `index` in the slide list of the slide (or
    /// master) whose `SlidePersistAtom` id is `slide_id`; empty when the document has none.
    pub fn outline(&self, slide_id: u32, index: u32) -> &[Pf9] {
        u16::try_from(index).ok().and_then(|i| self.outline.get(&(slide_id, i))).map_or(&[], Vec::as_slice)
    }
}

/// Reads the document's `___PPT9` tag from `document` (the `DocumentContainer`).
pub fn doc_ppt9<'a>(document: &Rec<'a>) -> DocPp9<'a> {
    let mut out = DocPp9::default();
    let Some(blob) = document.children_of(rt::LIST).find_map(|list| ppt9_blobs(&list).next()) else { return out };
    for r in Records::new(blob) {
        match r.kind {
            TEXT_MASTER_STYLE9 => out.masters.add(&r),
            BLIP_COLLECTION9 if out.blips.is_empty() => {
                out.blips = r.children_of(BLIP_ENTITY9).take(MAX_ENTRIES).map(|e| blip_entity(&e)).collect();
            }
            OUTLINE_TEXT_PROPS9 if out.outline.len() < MAX_ENTRIES => {
                for (key, props) in outline_props9(&r) {
                    if out.outline.len() >= MAX_ENTRIES {
                        break;
                    }
                    out.outline.entry(key).or_insert(props);
                }
            }
            _ => {}
        }
    }
    out
}

/// The entries of an `OutlineTextProps9Container`: `rgOutlineTextProps9Entry`, each an
/// `OutlineTextPropsHeaderExAtom` followed by its `StyleTextProp9Atom` (none -> empty entries).
/// A header without a readable `slideIdRef` is skipped; a props atom before any header is ignored.
fn outline_props9(r: &Rec) -> Vec<((u32, u16), Vec<Pf9>)> {
    let mut out: Vec<((u32, u16), Vec<Pf9>)> = vec![];
    for child in r.children() {
        match child.kind {
            OUTLINE_TEXT_PROPS_HEADER_EX => {
                if let Some(slide_id) = child.u32(0) {
                    out.push(((slide_id, child.instance), vec![]));
                }
            }
            STYLE_TEXT_PROP9 => {
                if let Some((_, props)) = out.last_mut()
                    && props.is_empty()
                {
                    *props = entries(child.data);
                }
            }
            _ => {}
        }
    }
    out
}

/// A `BlipEntityAtom`: `winBlipType` (1 byte), an unused byte, then the BLIP record.
fn blip_entity<'a>(e: &Rec<'a>) -> Option<Rec<'a>> {
    let r = Rec::at(e.data, 2)?;
    matches!(r.kind, 0xF01D..=0xF01F).then_some(r)
}

/// The levels of a `TextMasterStyle9Atom` ([MS-PPT] 2.9 `TextMasterStyle9Atom`) with text type
/// `instance`; a truncated or unreadable level ends the walk, keeping those before it.
///
/// The record may carry a 2-byte level field before each level, as `TextMasterStyleAtom` does for
/// text types 5 and up, but PowerPoint 2003 omits it in practice (its HalfBody and QuarterBody
/// records are byte-identical to its Body record). So the layout whose walk reads exactly `cLevels`
/// levels and ends at the end of the data wins; when both or neither fit, level fields are read
/// for text types 5 and up.
fn master_levels(data: &[u8], instance: u16) -> Vec<Pf9> {
    let with = master_levels_walk(data, true);
    let without = master_levels_walk(data, false);
    match (with, without) {
        ((l, true), (_, false)) | ((_, false), (l, true)) => l,
        ((w, _), (wo, _)) => {
            if instance >= 5 {
                w
            } else {
                wo
            }
        }
    }
}

/// Walks the levels with or without a level field before each; the flag is whether the walk read
/// exactly `cLevels` levels and ended exactly at the end of `data`.
fn master_levels_walk(data: &[u8], level_fields: bool) -> (Vec<Pf9>, bool) {
    let mut c = Cursor::new(data);
    let Some(n) = c.u16() else { return (vec![], false) };
    let mut out = vec![];
    for _ in 0..n.min(16) {
        if level_fields && c.u16().is_none() {
            break;
        }
        let Some(e) = pf9_cf9(&mut c) else { break };
        out.push(e);
    }
    let exact = out.len() == usize::from(n) && c.at == data.len();
    (out, exact)
}

/// Whether a `CString` body is `name`, up to its terminator.
fn cstring_is(data: &[u8], name: &str) -> bool {
    let units: Vec<u16> = data.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).take_while(|&u| u != 0).take(16).collect();
    String::from_utf16_lossy(&units) == name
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
    let e = pf9_cf9(c)?;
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

/// A `TextPFException9` then a `TextCFException9`; `None` when truncated or a mask is unknown.
fn pf9_cf9(c: &mut Cursor) -> Option<Pf9> {
    let pf = c.u32()?;
    let mut e = Pf9::default();
    if bit(pf, 23) {
        e.blip = Some(c.i16()?);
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
    Some(e)
}

#[cfg(test)]
#[path = "tests_pp9_level_fields.rs"]
mod tests_level_fields;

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
        assert_eq!(e, vec![Pf9 { has_auto_number: Some(true), ..Default::default() }]);
        assert_eq!(e[0].auto_number(), Some(("arabicPeriod", 1)));
    }

    #[test]
    fn start_below_one_clamps_and_high_schemes_fall_back() {
        let e = Pf9 { has_auto_number: Some(true), scheme: Some((20, -3)), blip: None };
        assert_eq!(e.auto_number(), Some(("arabicPeriod", 1)));
        assert_eq!(Pf9 { has_auto_number: Some(false), scheme: Some((1, 2)), blip: None }.auto_number(), None);
        // A huge smart-tag count does not overflow or allocate.
        let mut d = vec![0u8; 8];
        d.extend_from_slice(&(1u32 << 9).to_le_bytes());
        d.extend_from_slice(&u32::MAX.to_le_bytes());
        assert!(entries(&d).is_empty());
    }

    #[test]
    fn master_levels_read_level_fields_from_instance_5_and_fall_back_to_level_0() {
        let level = |auto: u16| {
            let mut v = (1u32 << 25).to_le_bytes().to_vec();
            v.extend_from_slice(&auto.to_le_bytes());
            v.extend_from_slice(&0u32.to_le_bytes());
            v
        };
        let mut d = 2u16.to_le_bytes().to_vec();
        for (i, a) in [1u16, 0].into_iter().enumerate() {
            d.extend_from_slice(&u16::try_from(i).unwrap().to_le_bytes());
            d.extend_from_slice(&level(a));
        }
        let m = DocPp9 { masters: MasterPp9 { masters: vec![(5, master_levels(&d, 5))] }, blips: vec![], outline: HashMap::new() };
        assert_eq!(m.master(5, 0).has_auto_number, Some(true));
        assert_eq!(m.master(5, 1).has_auto_number, Some(false));
        assert_eq!(m.master(5, 4).has_auto_number, Some(true), "missing level falls back to the first");
        assert_eq!(m.master(4, 0), Pf9::default());
        // A count larger than the data keeps the levels read.
        let mut short = 9u16.to_le_bytes().to_vec();
        short.extend_from_slice(&level(1));
        assert_eq!(master_levels(&short, 4).len(), 1);
    }
}
