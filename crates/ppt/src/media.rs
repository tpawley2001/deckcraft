//! Linked slide movies and sounds from [MS-PPT] 2.10.4–7, 2.10.25–26 and 2.10.33.

use std::collections::HashMap;

use crate::doc::rt;
use crate::record::Rec;

pub struct LinkedClip {
    pub path: String,
    pub video: bool,
    pub loop_play: bool,
    pub rewind: bool,
}

pub type Clips = HashMap<u32, LinkedClip>;

pub fn clips(document: &Rec) -> Clips {
    let mut out = Clips::new();
    let Some(list) = document.child(rt::EX_OBJ_LIST) else { return out };
    for entry in list.children() {
        let (body, video) = match entry.kind {
            rt::EX_AVI_MOVIE | rt::EX_MCI_MOVIE => {
                let Some(body) = entry.child(rt::EX_VIDEO) else { continue };
                (body, true)
            }
            rt::EX_WAV_AUDIO_LINK | rt::EX_MIDI_AUDIO => (entry, false),
            _ => continue,
        };
        let Some(atom) = body.child(rt::EX_MEDIA_ATOM).filter(|a| a.data.len() == 8) else { continue };
        let (Some(id), Some(flags)) = (atom.u32(0), atom.u16(4)) else { continue };
        // The path follows the descriptive sound strings in linked WAV containers. Other
        // linked media have only the path CString. Keep its spelling, including separators.
        let path = body.children_of(rt::CSTRING).filter(|r| r.instance == 0).last().and_then(|r| {
            // Record readers clip damaged bodies; a clipped path must not become a link.
            let declared = r.offset.checked_add(4).and_then(|at| crate::cfb::u32_at(body.data, at));
            if declared.map(|n| n as usize) != Some(r.data.len()) || r.data.len() % 2 != 0 {
                return None;
            }
            let units: Vec<u16> = r.data.as_chunks::<2>().0.iter().map(|b| u16::from_le_bytes(*b)).collect();
            String::from_utf16(&units).ok().filter(|s| !s.is_empty())
        });
        let Some(path) = path else { continue };
        out.entry(id).or_insert(LinkedClip { path, video, loop_play: flags & 1 != 0, rewind: flags & 2 != 0 });
    }
    out
}

pub fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

pub fn content_type(path: &str) -> &'static str {
    match file_name(path).rsplit_once('.').map(|(_, ext)| ext.to_ascii_lowercase()).as_deref() {
        Some("avi") => "video/x-msvideo",
        Some("mpg" | "mpeg") => "video/mpeg",
        Some("wmv") => "video/x-ms-wmv",
        Some("mov") => "video/quicktime",
        Some("mp4") => "video/mp4",
        Some("wav") => "audio/wav",
        Some("mid" | "midi") => "audio/midi",
        Some("mp3") => "audio/mpeg",
        Some("wma") => "audio/x-ms-wma",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record::build::{atom, container};

    fn string(instance: u16, text: &str) -> Vec<u8> {
        atom(rt::CSTRING, instance, &text.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<_>>())
    }

    #[test]
    fn wav_path_follows_descriptive_strings() {
        let media = atom(rt::EX_MEDIA_ATOM, 0, &[7, 0, 0, 0, 3, 0, 0, 0]);
        let wav = container(rt::EX_WAV_AUDIO_LINK, 0, &[media, string(0, "Chime"), string(1, "wav"), string(0, "C:\\sounds\\chime.wav")]);
        let bytes = container(rt::DOCUMENT, 0, &[container(rt::EX_OBJ_LIST, 0, &[wav])]);
        let parsed = Rec::at(&bytes, 0).map(|r| clips(&r)).unwrap_or_default();
        assert_eq!(parsed.get(&7).map(|c| c.path.as_str()), Some("C:\\sounds\\chime.wav"));
    }

    #[test]
    fn clipped_and_odd_paths_are_ignored() {
        for path in [atom(rt::CSTRING, 0, &[65]), {
            let mut bytes = string(0, "clip.avi");
            bytes.pop();
            bytes.pop();
            bytes
        }] {
            let media = atom(rt::EX_MEDIA_ATOM, 0, &[7, 0, 0, 0, 0, 0, 0, 0]);
            let midi = container(rt::EX_MIDI_AUDIO, 0, &[media, path]);
            let bytes = container(rt::DOCUMENT, 0, &[container(rt::EX_OBJ_LIST, 0, &[midi])]);
            assert!(Rec::at(&bytes, 0).is_some_and(|r| clips(&r).is_empty()));
        }
    }
}
