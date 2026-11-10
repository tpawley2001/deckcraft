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
mod pict;
mod pp10;
mod pp9;
mod record;
mod show;
mod sound;
mod text;
mod transition;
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

/// Read a password-protected `.ppt` / `.pot` / `.pps` file (stub: to be implemented).
pub fn import_with_password(_bytes: &[u8], _password: &str) -> Result<Presentation, PptError> {
    Err(PptError::Encrypted)
}

/// Read a `.ppt` / `.pot` / `.pps` file.
pub fn import(bytes: &[u8]) -> Result<Presentation, PptError> {
    let file = cfb::CompoundFile::open(bytes).map_err(|e| match e {
        cfb::CfbError::NotCfb => PptError::NotPpt,
        other => PptError::Damaged(other.to_string()),
    })?;
    let root = read_presentation(|name| file.read_root_stream(name));
    // A PowerPoint 95 & 97-2003 dual-format file keeps the 97 copy in a storage under the root;
    // PowerPoint opens that copy, so try it first and fall back to the root streams.
    let storage = read_presentation(|name| file.read_storage_stream(DUAL_STORAGE, name));
    match (storage, root) {
        (Ok(p), _) => Ok(p),
        (Err(PptError::Encrypted), _) => Err(PptError::Encrypted),
        (Err(_), root) => root,
    }
}

/// Name of the storage holding the PowerPoint 97-2003 copy in a PowerPoint 95 & 97 dual-format
/// file.
const DUAL_STORAGE: &str = "PP97_DUALSTORAGE";

/// Read the presentation from the streams `read` returns: the document stream, then the current
/// user and pictures streams, which cost only their own content when missing or damaged.
fn read_presentation(read: impl Fn(&str) -> Result<Vec<u8>, cfb::CfbError>) -> Result<Presentation, PptError> {
    let stream = read(DOCUMENT_STREAM).map_err(|e| match e {
        cfb::CfbError::NotFound(_) => PptError::NotPpt,
        other => PptError::Damaged(other.to_string()),
    })?;
    let current_user = read("Current User").unwrap_or_default();
    let pictures = read("Pictures").unwrap_or_default();
    let d = doc::read(&current_user, &stream)?;
    Ok(convert::convert(&d, &pictures))
}

#[cfg(test)]
mod tests;
