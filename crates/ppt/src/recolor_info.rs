//! RecolorInfoAtom (0x0FE7): a picture's or OLE preview's recolouring, from PowerPoint's Recolor Picture
//! dialog, applied to metafile pictures on import.
//!
//! STUB: the API the acceptance tests in `tests_recolor_info.rs` use; implement per the task spec.
#![allow(dead_code)]

/// One recolour entry: when `apply`, every colour equal to `from` becomes `to` (RGB).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RecolorEntry {
    pub apply: bool,
    pub from: [u8; 3],
    pub to: [u8; 3],
}

/// The parsed atom: colour entries (all metafile colours) and fill entries (brush colours only).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct RecolorInfo {
    pub colors: Vec<RecolorEntry>,
    pub fills: Vec<RecolorEntry>,
}

impl RecolorInfo {
    /// Parse the atom body (without its record header); None when it is too short.
    pub(crate) fn parse(_body: &[u8]) -> Option<RecolorInfo> {
        None
    }
}

/// `wmf` with its pen, brush and text colours recoloured; None when nothing changed.
pub(crate) fn recolor_wmf(_wmf: &[u8], _info: &RecolorInfo) -> Option<Vec<u8>> {
    None
}

/// `emf` with its pen, brush and text colours recoloured; None when nothing changed.
pub(crate) fn recolor_emf(_emf: &[u8], _info: &RecolorInfo) -> Option<Vec<u8>> {
    None
}
