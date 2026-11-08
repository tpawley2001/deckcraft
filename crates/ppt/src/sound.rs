//! Embedded sounds: the `SoundCollectionContainer` of the document container ([MS-PPT] 2.4.16).
//!
//! Each `SoundContainer` holds the sound's name, extension and id as `CString` atoms and its bytes
//! in a `SoundDataBlob`. Slides and actions refer to a sound by that id.

use crate::doc::rt;
use crate::record::Rec;

/// One embedded sound: its id, media name, content type and bytes.
pub struct Sound {
    pub id: u32,
    pub name: String,
    pub content_type: &'static str,
    pub data: Vec<u8>,
}

/// The content type for a sound's file extension (with or without its dot).
fn content_type(ext: &str) -> &'static str {
    match ext.trim_start_matches('.').to_ascii_lowercase().as_str() {
        "wav" => "audio/wav",
        "aif" | "aiff" => "audio/aiff",
        "mid" | "midi" => "audio/midi",
        _ => "application/octet-stream",
    }
}

/// The document's sounds, in collection order. A sound without a data blob or with an id that is
/// not a positive number is left out; the first sound with an id wins.
pub fn sounds(document: &Rec) -> Vec<Sound> {
    let mut out: Vec<Sound> = vec![];
    let Some(collection) = document.child(rt::SOUND_COLLECTION) else { return out };
    for s in collection.children_of(rt::SOUND) {
        let mut name = String::new();
        let mut ext = String::new();
        let mut id = None;
        for c in s.children_of(rt::CSTRING) {
            match c.instance {
                0 => name = crate::action::cstring(&c),
                1 => ext = crate::action::cstring(&c),
                2 => id = crate::action::cstring(&c).trim().parse::<u32>().ok().filter(|&v| v > 0),
                _ => {}
            }
        }
        let (Some(id), Some(blob)) = (id, s.child(rt::SOUND_DATA)) else { continue };
        if out.iter().any(|o| o.id == id) {
            continue;
        }
        let ext = if ext.is_empty() { ".wav".to_string() } else { ext.to_ascii_lowercase() };
        out.push(Sound { id, name: format!("{name}{ext}"), content_type: content_type(&ext), data: blob.data.to_vec() });
    }
    out
}
