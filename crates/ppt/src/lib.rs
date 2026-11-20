//! Legacy PowerPoint 97–2003 import (`.ppt`, `.pot`, `.pps`), written from Microsoft's public
//! Open Specifications: [MS-CFB] (the compound file container), [MS-PPT] (the presentation
//! records) and [MS-ODRAW] (the shapes and pictures).
//!
//! [`import`] reads a presentation leniently into the DeckCraft model: unknown records are
//! skipped, damaged ones are left out, and every size, count and depth is bounded. Saving goes
//! through the `.pptx` and native writers; there is no `.ppt` writer.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]

mod action;
mod anim;
mod blip;
mod cfb;
mod comments;
mod convert;
pub mod crypt;
mod doc;
mod draw;
mod geom;
mod media;
mod names;
mod ole;
mod pattern;
mod pict;
mod pict_emf;
mod picture_size;
mod pp10;
mod pp9;
mod props;
mod recolor_info;
mod record;
mod show;
mod sound;
mod text;
mod transition;
mod txstyles12;
mod view;
mod wordart;

use deckcraft_model::Presentation;

/// Name of the stream holding the presentation.
const DOCUMENT_STREAM: &str = "PowerPoint Document";

#[derive(Debug, thiserror::Error)]
pub enum PptError {
    #[error("not a PowerPoint 97-2003 presentation")]
    NotPpt,
    #[error("the presentation is password-protected")]
    Encrypted,
    #[error("the password is incorrect")]
    WrongPassword,
    #[error("the presentation was made by PowerPoint 95 or earlier")]
    TooOld,
    #[error("the presentation is damaged: {0}")]
    Damaged(String),
}

/// Does this look like a PowerPoint 97–2003 file (a compound file with a `PowerPoint Document`
/// stream)?
pub fn sniff(bytes: &[u8]) -> bool {
    cfb::sniff(bytes) && cfb::CompoundFile::open(bytes).is_ok_and(|f| f.root_names().iter().any(|n| n.eq_ignore_ascii_case(DOCUMENT_STREAM)))
}

/// Read a `.ppt` / `.pot` / `.pps` file that may be password-protected: an RC4 CryptoAPI encrypted
/// file ([MS-PPT] 2.3.7) is decrypted with `password` ([`PptError::WrongPassword`] when it doesn't
/// open it); an unencrypted file is read as [`import`] reads it. Other encryptions stay
/// [`PptError::Encrypted`].
pub fn import_with_password(bytes: &[u8], password: &str) -> Result<Presentation, PptError> {
    import_with_password_checked(bytes, password).map(|(p, _)| p)
}

/// [`import_with_password`], plus one message per slide the file lists whose object can't be
/// read (what a damaged file lost), as [`import_checked`] reports them.
pub fn import_with_password_checked(bytes: &[u8], password: &str) -> Result<(Presentation, Vec<String>), PptError> {
    import_inner(bytes, Some(password))
}

/// Read a `.ppt` / `.pot` / `.pps` file.
pub fn import(bytes: &[u8]) -> Result<Presentation, PptError> {
    import_checked(bytes).map(|(p, _)| p)
}

/// [`import`], plus one message per slide the file lists whose object can't be read: the slides a
/// damaged file lost.
pub fn import_checked(bytes: &[u8]) -> Result<(Presentation, Vec<String>), PptError> {
    import_inner(bytes, None)
}

fn import_inner(bytes: &[u8], password: Option<&str>) -> Result<(Presentation, Vec<String>), PptError> {
    let file = cfb::CompoundFile::open(bytes).map_err(|e| match e {
        cfb::CfbError::NotCfb => PptError::NotPpt,
        other => PptError::Damaged(other.to_string()),
    })?;
    let root = read_presentation(|name| file.read_root_stream(name), password);
    // A PowerPoint 95 & 97-2003 dual-format file keeps the 97 copy in a storage under the root;
    // PowerPoint opens that copy, so try it first and fall back to the root streams.
    let storage = read_presentation(|name| file.read_storage_stream(DUAL_STORAGE, name), password);
    match (storage, root) {
        (Ok(p), _) => Ok(p),
        (Err(PptError::Encrypted), _) => Err(PptError::Encrypted),
        (Err(PptError::WrongPassword), _) => Err(PptError::WrongPassword),
        (Err(_), root) => root,
    }
}

/// Name of the storage holding the PowerPoint 97-2003 copy in a PowerPoint 95 & 97 dual-format
/// file.
const DUAL_STORAGE: &str = "PP97_DUALSTORAGE";

/// Read the presentation from the streams `read` returns: the document stream, then the current
/// user and pictures streams, which cost only their own content when missing or damaged.
/// With a `password`, an encrypted document is decrypted first.
fn read_presentation(read: impl Fn(&str) -> Result<Vec<u8>, cfb::CfbError>, password: Option<&str>) -> Result<(Presentation, Vec<String>), PptError> {
    let stream = read(DOCUMENT_STREAM).map_err(|e| match e {
        cfb::CfbError::NotFound(_) => PptError::NotPpt,
        other => PptError::Damaged(other.to_string()),
    })?;
    let current_user = read("Current User").unwrap_or_default();
    let pictures = read("Pictures").unwrap_or_default();
    let doc_summary = read("\u{5}DocumentSummaryInformation").unwrap_or_default();
    let props = props::read_properties(&read("\u{5}SummaryInformation").unwrap_or_default(), &doc_summary);
    let hlinks = props::hyperlinks(&doc_summary);
    if let Some(password) = password
        && let Some(plain) = crypt::decrypt(&current_user, &stream, &pictures, password)?
    {
        let d = doc::read_decrypted(&current_user, &plain.document)?;
        let mut presentation = convert::convert(&d, &plain.pictures, &hlinks);
        presentation.props = props;
        return Ok((presentation, d.lost));
    }
    let d = doc::read(&current_user, &stream)?;
    let mut presentation = convert::convert(&d, &pictures, &hlinks);
    presentation.props = props;
    Ok((presentation, d.lost))
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_upstream_1137;
