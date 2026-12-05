//! Embedded sounds (`SoundCollectionContainer`, [MS-PPT] 2.4.16) referred to by slide transitions
//! (`SlideShowSlideInfoAtom.soundIdRef`, 2.6.6) and shape actions (`InteractiveInfoAtom.soundIdRef`, 2.6.10).
#![allow(clippy::unwrap_used)]

use deckcraft_model::text::Action;
use deckcraft_model::{MediaId, Presentation};

use super::super::{MASTER_ID, drawing, le32, slide_atom, streams, utf16};
use super::shape;
use crate::doc::rt;
use crate::record::Rec;
use crate::record::build::{atom, container};

const WAV: &[u8] = b"RIFF\x24\0\0\0WAVEfmt ";
const AIFF: &[u8] = b"FORM\0\0\0\x04AIFF";

fn cstring(instance: u16, s: &str) -> Vec<u8> {
    atom(rt::CSTRING, instance, &utf16(s))
}

fn sound(name: &str, ext: Option<&str>, id: &str, data: Option<&[u8]>) -> Vec<u8> {
    let mut kids = vec![cstring(0, name)];
    kids.extend(ext.map(|e| cstring(1, e)));
    kids.push(cstring(2, id));
    kids.extend(data.map(|d| atom(0x07E7, 0, d)));
    container(0x07E6, 0, &kids)
}

fn collection() -> Vec<u8> {
    container(
        0x07E4,
        0,
        &[
            atom(0x07E5, 0, &le32(&[9, 0, 0])),
            sound("Applause", Some(".WAV"), "1", Some(WAV)),
            sound("Chime", Some(".aiff"), "2", Some(AIFF)),
            sound("Broken", Some(".wav"), "x", Some(WAV)), // id not a number: skipped
            sound("NoData", Some(".wav"), "3", None),      // no blob: skipped
            sound("Dup", Some(".wav"), "1", Some(AIFF)),   // duplicate id: first wins
        ],
    )
}

/// slideTime 0, soundIdRef, direction 0, effect 0 (cut), flags, speed 1.
fn slide_info(sound_id: u32, flags: u16) -> Vec<u8> {
    let mut b = [0u8; 16];
    b[4..8].copy_from_slice(&sound_id.to_le_bytes());
    b[10..12].copy_from_slice(&flags.to_le_bytes());
    b[12] = 1;
    atom(rt::SLIDE_SHOW_SLIDE_INFO, 0, &b)
}

/// A click `InteractiveInfo` with the given action and sound.
fn action_info(action: u8, jump: u8, sound_id: u32) -> Vec<u8> {
    let mut body = le32(&[sound_id, 0]);
    body.extend_from_slice(&[action, 0, jump, 0, 0, 0, 0, 0]);
    container(rt::INTERACTIVE_INFO, 0, &[atom(rt::INTERACTIVE_INFO_ATOM, 0, &body)])
}

/// The `super::super::streams` deck with `extra` appended to the document container and its
/// slide rebuilt from `slide_extra` (after the slide atom) and `shapes`.
fn deck(extra: &[Vec<u8>], slide_extra: &[Vec<u8>], shapes: &[Vec<u8>]) -> Presentation {
    let (cu, doc, pics) = streams(0xE391_C05F);
    let parts: Vec<Rec> = crate::record::Records::new(&doc).collect();
    let mut kids = vec![parts[0].data.to_vec()];
    kids.extend_from_slice(extra);
    let document = container(rt::DOCUMENT, 0, &kids);
    let mut slide_kids = vec![slide_atom(1, MASTER_ID, 0x7)];
    slide_kids.extend_from_slice(slide_extra);
    slide_kids.push(drawing(None, shapes));
    let slide = container(rt::SLIDE, 0, &slide_kids);
    let raw = |r: &Rec| doc[r.offset..r.offset + 8 + r.data.len()].to_vec();
    let mut stream = vec![];
    let mut offsets = vec![];
    for part in [document, raw(&parts[1]), slide, raw(&parts[3])] {
        offsets.push(stream.len() as u32);
        stream.extend_from_slice(&part);
    }
    let dir_at = stream.len() as u32;
    let mut dir = vec![1u32 | (4 << 20)];
    dir.extend_from_slice(&offsets);
    stream.extend_from_slice(&atom(rt::PERSIST_DIRECTORY, 0, &le32(&dir)));
    let edit_at = stream.len() as u32;
    let mut edit = le32(&[0, 0x0300_03F4, 0, dir_at, 1, 5]);
    edit.extend_from_slice(&[0; 4]);
    stream.extend_from_slice(&atom(rt::USER_EDIT, 0, &edit));
    let mut cu = cu;
    cu[16..20].copy_from_slice(&edit_at.to_le_bytes());
    crate::import(&crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &stream), ("Pictures", &pics)])).unwrap()
}

/// (name, content type, bytes) of a media item.
fn media(p: &Presentation, id: MediaId) -> (String, String, Vec<u8>) {
    let m = p.media.iter().find(|m| m.id == id).expect("the media item");
    (m.name.clone(), m.content_type.clone(), m.data.to_vec())
}

const F_SOUND: u16 = 1 << 4;
const F_LOOP: u16 = 1 << 6;
const F_MANUAL: u16 = 1;

/// Guard: no sound collection, no media.
#[test]
fn no_sounds_no_media() {
    let p = deck(&[], &[slide_info(0, F_MANUAL)], &[]);
    assert!(p.media.is_empty());
    assert!(p.slides[0].transition.as_ref().is_none_or(|t| t.sound.is_none()));
}

#[test]
fn valid_sounds_become_media_once() {
    let p = deck(&[collection()], &[], &[]);
    let mut got: Vec<(String, String, Vec<u8>)> = p.media.iter().map(|m| media(&p, m.id)).collect();
    got.sort();
    assert_eq!(got, vec![("Applause.wav".into(), "audio/wav".into(), WAV.to_vec()), ("Chime.aiff".into(), "audio/aiff".into(), AIFF.to_vec())]);
}

#[test]
fn a_transition_plays_its_sound() {
    // A plain cut with only a looping sound is still a transition.
    let p = deck(&[collection()], &[slide_info(2, F_MANUAL | F_SOUND | F_LOOP)], &[]);
    let t = p.slides[0].transition.clone().expect("a sound-only transition");
    assert_eq!(media(&p, t.sound.unwrap()).0, "Chime.aiff");
    assert!(t.sound_loop && t.advance_on_click);
    assert_eq!(p.media.len(), 2, "the referenced sound is not added twice");
}

#[test]
fn transition_sound_needs_f_sound_and_a_known_id() {
    for (id, flags) in [(1, F_MANUAL), (7, F_MANUAL | F_SOUND), (3, F_MANUAL | F_SOUND)] {
        let p = deck(&[collection()], &[slide_info(id, flags)], &[]);
        assert!(p.slides[0].transition.as_ref().is_none_or(|t| t.sound.is_none()), "{id} {flags:#x}");
    }
}

#[test]
fn actions_play_their_sound() {
    let shapes = [
        shape(2049, &[action_info(3, 1, 1)]),  // next slide + Applause
        shape(2050, &[action_info(0, 0, 2)]),  // no action, only Chime
        shape(2051, &[action_info(0, 0, 0)]),  // nothing at all
        shape(2052, &[action_info(3, 1, 99)]), // unknown sound id: action kept, no sound
    ];
    let p = deck(&[collection()], &[], &shapes);
    let click = |i: usize| p.slides[0].shapes[i].click.clone();
    let a = click(0).unwrap();
    assert_eq!((a.action, media(&p, a.sound.unwrap()).0), (Action::NextSlide, "Applause.wav".into()));
    let b = click(1).unwrap();
    assert_eq!((b.action, media(&p, b.sound.unwrap()).0), (Action::NoAction, "Chime.aiff".into()));
    assert!(click(2).is_none());
    let d = click(3).unwrap();
    assert_eq!((d.action, d.sound), (Action::NextSlide, None));
}

/// Build sounds ([MS-PPT] 2.13.4 AnimationInfoAtom soundIdRef).
#[path = "tests_build_sound.rs"]
mod build_sound;

/// Stop Previous Sound on builds ([MS-PPT] 2.13.4 AnimationInfoAtom fStopSound).
#[path = "tests_stop_sound.rs"]
mod stop_sound;
