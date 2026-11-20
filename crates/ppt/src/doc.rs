//! The document structure of the `PowerPoint Document` stream ([MS-PPT] §2.1–2.4): the current
//! user's pointer to the last edit, the chain of edits with their persist directories (which map
//! object ids to stream offsets, newer edits winning), the document container and the lists of
//! masters, slides and notes.

use std::collections::{HashMap, HashSet};

use crate::PptError;
use crate::record::{Rec, Records};

pub mod rt {
    //! Record types used here ([MS-PPT] §2.13.24, [MS-ODRAW] §2.1.4).
    pub const DOCUMENT: u16 = 0x03E8;
    pub const DOCUMENT_ATOM: u16 = 0x03E9;
    pub const SLIDE: u16 = 0x03EE;
    pub const SLIDE_ATOM: u16 = 0x03EF;
    pub const NOTES: u16 = 0x03F0;
    pub const NOTES_ATOM: u16 = 0x03F1;
    pub const HANDOUT: u16 = 0x0FC9;
    pub const ENVIRONMENT: u16 = 0x03F2;
    pub const SLIDE_PERSIST_ATOM: u16 = 0x03F3;
    pub const MAIN_MASTER: u16 = 0x03F8;
    pub const SLIDE_SHOW_SLIDE_INFO: u16 = 0x03F9;
    pub const DRAWING_GROUP: u16 = 0x040B;
    pub const DRAWING: u16 = 0x040C;
    pub const EX_OBJ_REF_ATOM: u16 = 0x0BC1;
    pub const RECOLOR_INFO_ATOM: u16 = 0x0FE7;
    pub const EX_MEDIA_ATOM: u16 = 0x1004;
    pub const EX_VIDEO: u16 = 0x1005;
    pub const EX_AVI_MOVIE: u16 = 0x1006;
    pub const EX_MCI_MOVIE: u16 = 0x1007;
    pub const EX_MIDI_AUDIO: u16 = 0x100D;
    pub const EX_WAV_AUDIO_LINK: u16 = 0x100E;
    pub const EX_OBJ_LIST: u16 = 0x0409;
    pub const EX_HYPERLINK_ATOM: u16 = 0x0FD3;
    pub const EX_HYPERLINK: u16 = 0x0FD7;
    pub const CSTRING: u16 = 0x0FBA;
    pub const SLIDE_SHOW_DOC_INFO: u16 = 0x0401;
    pub const NAMED_SHOWS: u16 = 0x0410;
    pub const NAMED_SHOW: u16 = 0x0411;
    pub const NAMED_SHOW_SLIDES: u16 = 0x0412;
    pub const EX_OLE_OBJ_ATOM: u16 = 0x0FC3;
    pub const EX_OLE_EMBED: u16 = 0x0FCC;
    pub const EX_OLE_OBJ_STG: u16 = 0x1011;
    pub const INTERACTIVE_INFO: u16 = 0x0FF2;
    pub const INTERACTIVE_INFO_ATOM: u16 = 0x0FF3;
    pub const SOUND_COLLECTION: u16 = 0x07E4;
    pub const SOUND: u16 = 0x07E6;
    pub const SOUND_DATA: u16 = 0x07E7;
    /// `TextInteractiveInfoAtom`: the text range an `InteractiveInfo` container applies to.
    pub const TEXT_INTERACTIVE_INFO_ATOM: u16 = 0x0FDF;
    pub const COLOR_SCHEME: u16 = 0x07F0;
    pub const LIST: u16 = 0x07D0;
    pub const SLIDE_VIEW_INFO: u16 = 0x03FA;
    pub const GUIDE_ATOM: u16 = 0x03FB;
    pub const SLIDE_VIEW_INFO_ATOM: u16 = 0x03FE;
    pub const FONT_COLLECTION: u16 = 0x07D5;
    pub const OUTLINE_TEXT_REF: u16 = 0x0F9E;
    pub const TEXT_HEADER: u16 = 0x0F9F;
    pub const TEXT_CHARS: u16 = 0x0FA0;
    pub const STYLE_TEXT_PROP: u16 = 0x0FA1;
    pub const TEXT_MASTER_STYLE: u16 = 0x0FA3;
    pub const TEXT_CF_EXCEPTION: u16 = 0x0FA4;
    pub const TEXT_PF_EXCEPTION: u16 = 0x0FA5;
    pub const TEXT_RULER: u16 = 0x0FA6;
    pub const TEXT_BYTES: u16 = 0x0FA8;
    pub const FONT_ENTITY: u16 = 0x0FB7;
    pub const SLIDE_NUMBER_MC: u16 = 0x0FD8;
    pub const HEADERS_FOOTERS: u16 = 0x0FD9;
    pub const HEADERS_FOOTERS_ATOM: u16 = 0x0FDA;
    pub const SLIDE_LIST_WITH_TEXT: u16 = 0x0FF0;
    pub const USER_EDIT: u16 = 0x0FF5;
    pub const CURRENT_USER: u16 = 0x0FF6;
    pub const DATETIME_MC: u16 = 0x0FF7;
    pub const GENERIC_DATE_MC: u16 = 0x0FF8;
    pub const HEADER_MC: u16 = 0x0FF9;
    pub const FOOTER_MC: u16 = 0x0FFA;
    pub const PLACEHOLDER_ATOM: u16 = 0x0BC3;
    pub const PERSIST_DIRECTORY: u16 = 0x1772;
    pub const CRYPT_SESSION: u16 = 0x2F14;

    pub const DGG_CONTAINER: u16 = 0xF000;
    pub const BSTORE: u16 = 0xF001;
    pub const DG_CONTAINER: u16 = 0xF002;
    pub const SPGR_CONTAINER: u16 = 0xF003;
    pub const SP_CONTAINER: u16 = 0xF004;
    pub const SOLVER_CONTAINER: u16 = 0xF005;
    pub const FBSE: u16 = 0xF007;
    pub const FSPGR: u16 = 0xF009;
    pub const FSP: u16 = 0xF00A;
    pub const FOPT: u16 = 0xF00B;
    pub const CLIENT_TEXTBOX: u16 = 0xF00D;
    pub const CHILD_ANCHOR: u16 = 0xF00F;
    pub const CONNECTOR_RULE: u16 = 0xF012;
    pub const CLIENT_ANCHOR: u16 = 0xF010;
    pub const CLIENT_DATA: u16 = 0xF011;
    pub const SECONDARY_FOPT: u16 = 0xF121;
    pub const TERTIARY_FOPT: u16 = 0xF122;
}

/// `headerToken` of a `CurrentUserAtom` for an encrypted document.
pub(crate) const ENCRYPTED_TOKEN: u32 = 0xF3D1_C4DF;
/// `headerToken` of an unencrypted PowerPoint 97+ document.
const PLAIN_TOKEN: u32 = 0xE391_C05F;
/// Edits followed at most along the `offsetLastEdit` chain.
const MAX_EDITS: usize = 4096;

/// A master, slide or notes page as listed in a `SlideListWithTextContainer`.
#[derive(Clone, Debug)]
pub struct Listed<'a> {
    /// The container (`SlideContainer`, `MainMasterContainer`, `NotesContainer`).
    pub rec: Rec<'a>,
    /// The id other records use for it (`SlideAtom.masterIdRef`, `NotesAtom.slideIdRef`).
    pub slide_id: u32,
    /// The outline text stored in the list after its `SlidePersistAtom` (placeholders point at it
    /// with an `OutlineTextRefAtom`).
    pub outline: Vec<Records<'a>>,
}

/// The parsed structure of a `.ppt`.
pub struct Doc<'a> {
    pub document: Rec<'a>,
    pub masters: Vec<Listed<'a>>,
    pub slides: Vec<Listed<'a>>,
    pub notes: Vec<Listed<'a>>,
    /// The `PowerPoint Document` stream and its persist object directory (persist id to offset).
    stream: &'a [u8],
    persist: HashMap<u32, usize>,
    /// The notes master (`DocumentAtom.notesMasterPersistIdRef`, a `NotesContainer`).
    pub notes_master: Option<Rec<'a>>,
    /// The handout master (`DocumentAtom.handoutMasterPersistIdRef`, a `HandoutContainer`).
    pub handout_master: Option<Rec<'a>>,
    /// Slides the slide list names but whose objects couldn't be found: what a damaged file lost.
    pub lost: Vec<String>,
}

/// Read the structure from the `Current User` and `PowerPoint Document` streams.
pub fn read<'a>(current_user: &[u8], stream: &'a [u8]) -> Result<Doc<'a>, PptError> {
    read_with(current_user, stream, false)
}

/// [`read`] over streams that `crate::crypt` has already decrypted: the encryption marks (the
/// current user's token, `encryptSessionPersistIdRef`, the `CryptSession10Container`) are
/// expected then rather than refused.
pub fn read_decrypted<'a>(current_user: &[u8], stream: &'a [u8]) -> Result<Doc<'a>, PptError> {
    read_with(current_user, stream, true)
}

/// The newest `UserEditAtom`'s offset, from the current user (falling back to the last edit in the
/// stream), and whether the current user marks the document as encrypted.
pub fn current_edit(current_user: &[u8], stream: &[u8]) -> Result<(usize, bool), PptError> {
    let mut edit_at = None;
    let mut encrypted = false;
    // [MS-PPT] allows only the two tokens. Any other value (or none, in a truncated record) is a
    // damaged PowerPoint 97 file or an older format; only the scan below can tell which.
    let mut unknown_token = false;
    // The current user names the newest edit; without it (some writers omit the stream), scan
    // for the last UserEditAtom in the stream.
    if let Some(cu) = Rec::at(current_user, 0).filter(|r| r.kind == rt::CURRENT_USER) {
        match cu.u32(4) {
            Some(ENCRYPTED_TOKEN) => encrypted = true,
            Some(PLAIN_TOKEN) => {}
            _ => unknown_token = true,
        }
        if !unknown_token {
            edit_at = cu.u32(8).map(|v| v as usize);
        }
    }
    let edit_at = match edit_at.filter(|&at| Rec::at(stream, at).is_some_and(|r| r.kind == rt::USER_EDIT)) {
        Some(at) => at,
        None => Records::new(stream).filter(|r| r.kind == rt::USER_EDIT).last().map(|r| r.offset).ok_or_else(|| {
            if encrypted {
                PptError::Encrypted
            } else if unknown_token {
                PptError::TooOld
            } else {
                PptError::Damaged("no edit record".to_string())
            }
        })?,
    };
    Ok((edit_at, encrypted))
}

/// What the chain of edits says: the persist object directory (newest entry per id wins), the
/// document's persist id and the newest edit's `encryptSessionPersistIdRef`.
pub struct Edits {
    pub persist: HashMap<u32, usize>,
    pub doc_ref: Option<u32>,
    pub crypt_ref: Option<u32>,
}

/// Walk the edits from the one at `edit_at`, newest first. `UserEditAtom` and
/// `PersistDirectoryAtom` records are never encrypted ([MS-PPT] 2.3.7.1).
pub fn edits(stream: &[u8], edit_at: usize) -> Edits {
    let mut persist: HashMap<u32, usize> = HashMap::new();
    let mut doc_ref = None;
    let mut crypt_ref = None;
    let mut first = true;
    let mut seen = HashSet::new();
    // Many edits may name one persist directory; it is read once (its first reading wins anyway).
    let mut dirs_seen = HashSet::new();
    // All directories together are read within one stream's worth of words. Real directories
    // don't overlap, so they fit. Hostile ones nested inside each other would otherwise each be
    // read to the end of the stream, once per edit (MAX_EDITS × the stream).
    let mut words = stream.len() / 4;
    // The chain ends at an edit whose previous offset is 0. Ending anywhere else (a loop, an
    // offset that isn't an edit, too many edits) means older edits were cut off.
    let mut broken = true;
    let mut at = edit_at;
    for _ in 0..MAX_EDITS {
        if !seen.insert(at) {
            break;
        }
        let Some(edit) = Rec::at(stream, at).filter(|r| r.kind == rt::USER_EDIT) else { break };
        if first {
            first = false;
            doc_ref = edit.u32(16);
            // An encryptSessionPersistIdRef follows only in encrypted documents.
            crypt_ref = edit.u32(28);
        }
        if let Some(dir) =
            edit.u32(12).filter(|&o| dirs_seen.insert(o)).and_then(|o| Rec::at(stream, o as usize)).filter(|r| r.kind == rt::PERSIST_DIRECTORY)
        {
            read_persist_directory(dir.data, &mut persist, &mut words);
        }
        match edit.u32(8) {
            Some(0) => {
                broken = false;
                break;
            }
            None => break,
            Some(prev) => at = prev as usize,
        }
    }
    if broken {
        // Recover what the cut-off edits held: every edit in the stream, newest (last written)
        // first, fills only the persist ids the chain left unset.
        log::warn!("ppt: the edit history is broken; reading every edit in the stream");
        let mut all: Vec<Rec> = Records::new(stream).filter(|r| r.kind == rt::USER_EDIT).take(MAX_EDITS).collect();
        all.reverse();
        for edit in all {
            if let Some(dir) =
                edit.u32(12).filter(|&o| dirs_seen.insert(o)).and_then(|o| Rec::at(stream, o as usize)).filter(|r| r.kind == rt::PERSIST_DIRECTORY)
            {
                read_persist_directory(dir.data, &mut persist, &mut words);
            }
        }
    }
    Edits { persist, doc_ref, crypt_ref }
}

fn read_with<'a>(current_user: &[u8], stream: &'a [u8], decrypted: bool) -> Result<Doc<'a>, PptError> {
    let damaged = |s: &str| PptError::Damaged(s.to_string());
    let (edit_at, encrypted) = current_edit(current_user, stream)?;
    if encrypted && !decrypted {
        return Err(PptError::Encrypted);
    }
    let Edits { persist, doc_ref, crypt_ref } = edits(stream, edit_at);
    if crypt_ref.is_some() && !decrypted {
        return Err(PptError::Encrypted);
    }
    let lookup = |id: u32| persist.get(&id).and_then(|&o| Rec::at(stream, o));
    let document = doc_ref.and_then(lookup).filter(|r| r.kind == rt::DOCUMENT).ok_or_else(|| damaged("no document container"))?;
    if !decrypted && lookup_kind(&persist, stream, rt::CRYPT_SESSION) {
        return Err(PptError::Encrypted);
    }
    // The notes and handout masters are named by persist id from the DocumentAtom ([MS-PPT]
    // 2.4.2, offsets 24 and 28; 0 = none). A reference to anything else is ignored.
    let master_ref = |offset: usize, kind: u16| {
        document.child(rt::DOCUMENT_ATOM).and_then(|a| a.u32(offset)).filter(|&id| id != 0).and_then(lookup).filter(|r| r.kind == kind)
    };
    let notes_master = master_ref(24, rt::NOTES);
    let handout_master = master_ref(28, rt::HANDOUT);
    let mut doc =
        Doc { document, masters: vec![], slides: vec![], notes: vec![], stream, persist: HashMap::new(), notes_master, handout_master, lost: vec![] };
    // Each object is listed once. PowerPoint never lists one twice, and a hostile file that lists a
    // big drawing many times would otherwise have it converted again for every listing (shapes ×
    // listings, from linear input).
    let mut listed = HashSet::new();
    for list in document.children_of(rt::SLIDE_LIST_WITH_TEXT) {
        let out = match list.instance {
            0 => &mut doc.slides,
            1 => &mut doc.masters,
            2 => &mut doc.notes,
            _ => continue,
        };
        let mut current: Option<Listed> = None;
        for r in list.children() {
            if r.kind == rt::SLIDE_PERSIST_ATOM {
                if let Some(l) = current.take() {
                    out.push(l);
                }
                let (Some(pid), Some(slide_id)) = (r.u32(0), r.u32(12)) else { continue };
                match lookup(pid) {
                    Some(rec) if !listed.insert(rec.offset) => log::warn!("ppt: persist id {pid} is listed again; skipped"),
                    Some(rec) => current = Some(Listed { rec, slide_id, outline: vec![] }),
                    None => {
                        log::warn!("ppt: slide persist id {pid} has no object");
                        if list.instance == 0 {
                            doc.lost.push(format!("slide {slide_id}"));
                        }
                    }
                }
            } else if r.kind == rt::TEXT_HEADER
                && let Some(l) = current.as_mut()
            {
                // An outline text block starts at its header and runs to the next header or persist atom.
                let rest = list.data.get(r.offset..).unwrap_or(&[]);
                l.outline.push(Records::new(rest));
            }
        }
        if let Some(l) = current.take() {
            out.push(l);
        }
    }
    doc.persist = persist;
    Ok(doc)
}

/// Read one persist directory into `persist`, taking each word read from `words`.
fn read_persist_directory(b: &[u8], persist: &mut HashMap<u32, usize>, words: &mut usize) {
    let mut c = crate::record::Cursor::new(b);
    let mut next = |c: &mut crate::record::Cursor| {
        *words = words.checked_sub(1)?;
        c.u32()
    };
    while let Some(head) = next(&mut c) {
        let first = head & 0x000F_FFFF;
        let count = head >> 20;
        for k in 0..count {
            let Some(off) = next(&mut c) else { return };
            persist.entry(first.saturating_add(k)).or_insert(off as usize);
        }
    }
}

fn lookup_kind(persist: &HashMap<u32, usize>, stream: &[u8], kind: u16) -> bool {
    persist.values().any(|&o| Rec::at(stream, o).is_some_and(|r| r.kind == kind))
}

/// The `DocumentAtom`: slide and notes sizes in master units (576 per inch), first slide number.
pub struct DocumentAtom {
    pub slide_w: i32,
    pub slide_h: i32,
    pub notes_w: i32,
    pub notes_h: i32,
    pub first_slide_number: u16,
    /// `fOmitTitlePlace`: no date, footer or slide number on slides that follow a title master.
    pub omit_title_place: bool,
}

impl<'a> Doc<'a> {
    /// The top-level record a persist id names, if the directory has it and it is whole.
    pub fn persist_object(&self, id: u32) -> Option<Rec<'a>> {
        self.persist.get(&id).and_then(|&o| Rec::at(self.stream, o))
    }

    pub fn document_atom(&self) -> Option<DocumentAtom> {
        let a = self.document.child(rt::DOCUMENT_ATOM)?;
        Some(DocumentAtom {
            slide_w: a.i32(0)?,
            slide_h: a.i32(4)?,
            notes_w: a.i32(8)?,
            notes_h: a.i32(12)?,
            first_slide_number: a.u16(32).unwrap_or(1),
            omit_title_place: a.u8(37).is_some_and(|b| b != 0),
        })
    }
}

/// The `SlideAtom` of a slide or master.
#[derive(Clone, Copy, Debug, Default)]
pub struct SlideAtom {
    /// `SlideLayoutType`.
    pub geom: u32,
    pub master_id: u32,
    pub follow_master_objects: bool,
    pub follow_master_scheme: bool,
    pub follow_master_background: bool,
}

pub fn slide_atom(container: &Rec) -> SlideAtom {
    let Some(a) = container.child(rt::SLIDE_ATOM) else {
        return SlideAtom { follow_master_objects: true, follow_master_scheme: true, follow_master_background: true, ..Default::default() };
    };
    let flags = a.u16(20).unwrap_or(0x7);
    SlideAtom {
        geom: a.u32(0).unwrap_or(0),
        master_id: a.u32(12).unwrap_or(0),
        follow_master_objects: flags & 0x1 != 0,
        follow_master_scheme: flags & 0x2 != 0,
        follow_master_background: flags & 0x4 != 0,
    }
}

/// The `HeadersFootersAtom` flags ([MS-PPT] §2.4.15.3).
#[derive(Clone, Copy, Debug, Default)]
pub struct HeadersFootersAtom {
    /// The raw flags word: bit 0 `fHasDate`, 1 `fHasTodayDate`, 2 `fHasUserDate`, 3
    /// `fHasSlideNumber`, 4 `fHasHeader`, 5 `fHasFooter`.
    pub flags: u16,
    pub format_id: i16,
}

impl HeadersFootersAtom {
    fn has(&self, bit: u16) -> bool {
        self.flags & (1 << bit) != 0
    }
    pub fn has_date(&self) -> bool {
        self.has(0)
    }
    /// The dialog date-list index is meaningful only for an automatic date.
    pub fn date_kind(&self) -> String {
        let index = if self.has(1) && (0..13).contains(&self.format_id) { self.format_id + 1 } else { 1 };
        format!("datetime{index}")
    }
    pub fn has_user_date(&self) -> bool {
        self.has(2)
    }
    pub fn has_slide_number(&self) -> bool {
        self.has(3)
    }
    pub fn has_header(&self) -> bool {
        self.has(4)
    }
    pub fn has_footer(&self) -> bool {
        self.has(5)
    }
}

/// The header and footer settings of a `SlideHeadersFootersContainer` or
/// `NotesHeadersFootersContainer` ([MS-PPT] §2.4.15).
#[derive(Clone, Debug, Default)]
pub struct HeadersFooters {
    pub atom: HeadersFootersAtom,
    /// `UserDateAtom`: the fixed date text.
    pub user_date: String,
    /// `HeaderAtom`: the notes page header text.
    pub header: String,
    /// `FooterAtom`: the footer text.
    pub footer: String,
}

/// A `CString` record's text: UTF-16LE up to the first NUL, at most 255 units.
fn cstring(r: &Rec) -> String {
    let units: Vec<u16> = r.data.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).take_while(|&u| u != 0).take(255).collect();
    String::from_utf16_lossy(&units)
}

/// The header and footer settings in a `HeadersFootersContainer` of `instance` (3 for slides, 4
/// for notes and handouts) under the document container.
pub fn headers_footers(doc: &Doc, instance: u16) -> Option<HeadersFooters> {
    headers_footers_in(&doc.document, instance)
}

/// Read only direct children, keeping per-slide settings separate from document settings.
pub fn headers_footers_in(parent: &Rec, instance: u16) -> Option<HeadersFooters> {
    let c = parent.children_of(rt::HEADERS_FOOTERS).find(|r| r.instance == instance)?;
    let a = c.child(rt::HEADERS_FOOTERS_ATOM)?;
    let flags = a.u16(2).unwrap_or(0);
    let text = |instance: u16| c.children_of(rt::CSTRING).find(|r| r.instance == instance).map(|r| cstring(&r)).unwrap_or_default();
    Some(HeadersFooters {
        atom: HeadersFootersAtom { flags, format_id: a.i16(0).unwrap_or(0) },
        user_date: text(0),
        header: text(1),
        footer: text(2),
    })
}

/// Font names by index (`FontCollectionContainer` in the environment).
pub fn fonts(doc: &Doc) -> Vec<String> {
    let Some(coll) = doc.document.child(rt::ENVIRONMENT).and_then(|e| e.child(rt::FONT_COLLECTION)) else { return vec![] };
    coll.children_of(rt::FONT_ENTITY)
        .map(|f| {
            let units: Vec<u16> = (0..32).filter_map(|i| f.u16(i * 2)).take_while(|&u| u != 0).collect();
            String::from_utf16_lossy(&units)
        })
        .collect()
}

/// The character set and pitch/family of each font entity, in the same order as [`fonts`]:
/// `lfCharSet` (byte 64) and `lfPitchAndFamily` (byte 67) of each `FontEntityAtom` ([MS-PPT]
/// 2.9.8). A field the atom is too short to hold is `None`.
pub fn font_attrs(doc: &Doc) -> Vec<FontAttrs> {
    let Some(coll) = doc.document.child(rt::ENVIRONMENT).and_then(|e| e.child(rt::FONT_COLLECTION)) else { return vec![] };
    coll.children_of(rt::FONT_ENTITY).map(|f| FontAttrs { charset: f.u8(64), pitch_family: f.u8(67) }).collect()
}

/// The encoding hints of one font entity ([`font_attrs`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FontAttrs {
    /// `lfCharSet`: 0 ANSI, 2 SYMBOL, 0x80 SHIFTJIS, ...
    pub charset: Option<u8>,
    /// `lfPitchAndFamily`: pitch in the low bits, family in the high nibble.
    pub pitch_family: Option<u8>,
}
