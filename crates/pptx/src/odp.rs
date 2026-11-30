//! OpenDocument presentation (`.odp`) import. Stub: to be replaced by the real reader.

use deckcraft_model::Presentation;

use crate::PptxError;

pub(crate) fn sniff(_bytes: &[u8]) -> bool {
    false
}

pub(crate) fn import(_bytes: &[u8]) -> Result<Presentation, PptxError> {
    Err(PptxError::Unsupported("OpenDocument presentations".into()))
}
