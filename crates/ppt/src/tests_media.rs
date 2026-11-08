//! Linked movies and sounds ([MS-PPT] 2.10.4 ExAviMovieContainer, 2.10.25 ExMCIMovieContainer,
//! 2.10.26 ExMIDIAudioContainer, 2.10.33 ExWAVAudioLinkContainer, 2.10.5 ExVideoContainer,
//! 2.10.6 ExMediaAtom, 2.10.7 UncOrLocalPathAtom) referenced from a shape's client data by an
//! ExObjRefAtom (2.7.7) open as linked media clips.
#![allow(clippy::unwrap_used)]

use deckcraft_model::{MediaClip, Presentation, ShapeKind};

use super::super::{fopt, fsp, le32};
use super::{cstring, file_with, shape};
use crate::draw::prop;
use crate::record::build::{atom, container};

const EX_OBJ_LIST: u16 = 0x0409;
const EX_OBJ_LIST_ATOM: u16 = 0x040A;
const EX_MEDIA_ATOM: u16 = 0x1004;
const EX_VIDEO: u16 = 0x1005;
const EX_AVI_MOVIE: u16 = 0x1006;
const EX_MCI_MOVIE: u16 = 0x1007;
const EX_MIDI_AUDIO: u16 = 0x100D;
const EX_WAV_AUDIO_LINK: u16 = 0x100E;
const EX_OBJ_REF_ATOM: u16 = 0x0BC1;

const LOOP: u16 = 0x1;
const REWIND: u16 = 0x2;

/// An ExMediaAtom: exObjId, flags, unused.
fn media_atom(id: u32, flags: u16) -> Vec<u8> {
    let mut b = id.to_le_bytes().to_vec();
    b.extend_from_slice(&flags.to_le_bytes());
    b.extend_from_slice(&[0, 0]);
    atom(EX_MEDIA_ATOM, 0, &b)
}

/// A movie container (`EX_AVI_MOVIE` / `EX_MCI_MOVIE`) around its ExVideoContainer.
fn movie(kind: u16, id: u32, flags: u16, path: Option<&str>) -> Vec<u8> {
    let mut kids = vec![media_atom(id, flags)];
    kids.extend(path.map(|p| cstring(0, p)));
    container(kind, 0, &[container(EX_VIDEO, 0, &kids)])
}

/// A linked sound container (`EX_WAV_AUDIO_LINK` / `EX_MIDI_AUDIO`).
fn sound(kind: u16, id: u32, flags: u16, path: Option<&str>) -> Vec<u8> {
    let mut kids = vec![media_atom(id, flags)];
    kids.extend(path.map(|p| cstring(0, p)));
    container(kind, 0, &kids)
}

fn obj_list(entries: &[Vec<u8>]) -> Vec<u8> {
    let mut kids = vec![atom(EX_OBJ_LIST_ATOM, 0, &20u32.to_le_bytes())];
    kids.extend_from_slice(entries);
    container(EX_OBJ_LIST, 0, &kids)
}

fn obj_ref(id: u32) -> Vec<u8> {
    atom(EX_OBJ_REF_ATOM, 0, &id.to_le_bytes())
}

/// The standard media list used by most tests.
fn media_list() -> Vec<u8> {
    obj_list(&[
        movie(EX_AVI_MOVIE, 7, LOOP, Some("C:\\clips\\intro.avi")),
        movie(EX_MCI_MOVIE, 8, REWIND, Some("\\\\server\\share\\Talk.MPG")),
        sound(EX_WAV_AUDIO_LINK, 9, 0, Some("C:\\snd\\chime.wav")),
        sound(EX_MIDI_AUDIO, 10, LOOP | REWIND, Some("song.mid")),
        movie(EX_AVI_MOVIE, 11, 0, Some("D:/odd/clip.xyz")),
        movie(EX_MCI_MOVIE, 12, 0, None),
    ])
}

/// A deck whose slide has one rectangle per entry, each with the given client data children.
fn import(shapes: &[Vec<Vec<u8>>]) -> Presentation {
    let shapes: Vec<Vec<u8>> = shapes.iter().enumerate().map(|(i, kids)| shape(2049 + i as u32, kids)).collect();
    crate::import(&file_with(&[media_list()], &shapes)).unwrap()
}

fn clip(p: &Presentation, i: usize) -> &MediaClip {
    match &p.slides[0].shapes[i].kind {
        ShapeKind::Media(m) => m,
        other => panic!("shape {i} is not a media clip: {other:?}"),
    }
}

/// (name, content type, link, data length) of a clip's media item.
fn item(p: &Presentation, m: &MediaClip) -> (String, String, Option<String>, usize) {
    let it = p.media(m.media).unwrap();
    (it.name.clone(), it.content_type.clone(), it.link.clone(), it.data.len())
}

/// Guard: shapes without an ExObjRefAtom are not media, even when the deck lists media.
#[test]
fn shapes_without_a_reference_are_not_media() {
    let p = import(&[vec![], vec![]]);
    assert_eq!(p.slides[0].shapes.len(), 2);
    assert!(p.slides[0].shapes.iter().all(|s| !matches!(s.kind, ShapeKind::Media(_))));
}

#[test]
fn linked_movies_become_video_clips() {
    let p = import(&[vec![obj_ref(7)], vec![obj_ref(8)]]);
    let a = clip(&p, 0);
    assert!(a.video && a.loop_play && !a.rewind);
    assert_eq!(a.volume, 1.0);
    assert_eq!(a.poster, None);
    assert_eq!(item(&p, a), ("intro.avi".into(), "video/x-msvideo".into(), Some("C:\\clips\\intro.avi".into()), 0));
    let b = clip(&p, 1);
    assert!(b.video && !b.loop_play && b.rewind);
    assert_eq!(item(&p, b), ("Talk.MPG".into(), "video/mpeg".into(), Some("\\\\server\\share\\Talk.MPG".into()), 0));
    assert_ne!(a.media, b.media);
}

#[test]
fn linked_sounds_become_audio_clips() {
    let p = import(&[vec![obj_ref(9)], vec![obj_ref(10)]]);
    let w = clip(&p, 0);
    assert!(!w.video && !w.loop_play && !w.rewind);
    assert_eq!(item(&p, w), ("chime.wav".into(), "audio/wav".into(), Some("C:\\snd\\chime.wav".into()), 0));
    let m = clip(&p, 1);
    assert!(!m.video && m.loop_play && m.rewind);
    assert_eq!(item(&p, m), ("song.mid".into(), "audio/midi".into(), Some("song.mid".into()), 0));
}

#[test]
fn unknown_extensions_get_a_generic_content_type() {
    let p = import(&[vec![obj_ref(11)]]);
    let c = clip(&p, 0);
    assert_eq!(item(&p, c), ("clip.xyz".into(), "application/octet-stream".into(), Some("D:/odd/clip.xyz".into()), 0));
}

#[test]
fn shapes_with_the_same_id_share_one_media_item() {
    let p = import(&[vec![obj_ref(7)], vec![obj_ref(7)], vec![obj_ref(9)]]);
    assert_eq!(clip(&p, 0).media, clip(&p, 1).media);
    assert_ne!(clip(&p, 0).media, clip(&p, 2).media);
    let linked: Vec<_> = p.media.iter().filter(|m| m.link.is_some()).collect();
    assert_eq!(linked.len(), 2);
}

/// A picture frame referencing a movie keeps its picture as the poster frame.
#[test]
fn a_picture_keeps_its_poster_frame() {
    let picture = container(
        crate::doc::rt::SP_CONTAINER,
        0,
        &[
            fsp(75, 2049, 0xA00),
            fopt(&[(prop::PIB, 1)]),
            super::super::anchor(100, 100, 300, 300),
            container(crate::doc::rt::CLIENT_DATA, 0, &[obj_ref(7)]),
        ],
    );
    let p = crate::import(&file_with(&[media_list()], &[picture])).unwrap();
    let c = clip(&p, 0);
    assert!(c.video);
    let poster = p.media(c.poster.unwrap()).unwrap();
    assert_eq!(poster.content_type, "image/png");
    assert!(!poster.data.is_empty());
    assert_eq!(item(&p, c).2.as_deref(), Some("C:\\clips\\intro.avi"));
}

/// Dangling ids, a movie without a path, a truncated media atom and a truncated reference stay
/// what they are today, and never panic.
#[test]
fn unusable_references_are_not_media() {
    let truncated_media = container(EX_AVI_MOVIE, 0, &[container(EX_VIDEO, 0, &[atom(EX_MEDIA_ATOM, 0, &le32(&[13])), cstring(0, "x.avi")])]);
    let shapes = vec![
        shape(2049, &[obj_ref(99)]),
        shape(2050, &[obj_ref(12)]),
        shape(2051, &[obj_ref(13)]),
        shape(2052, &[atom(EX_OBJ_REF_ATOM, 0, &[7, 0])]),
    ];
    let list = obj_list(&[movie(EX_MCI_MOVIE, 12, 0, None), truncated_media, movie(EX_AVI_MOVIE, 7, 0, Some("C:\\clips\\intro.avi"))]);
    let p = crate::import(&file_with(&[list], &shapes)).unwrap();
    assert_eq!(p.slides[0].shapes.len(), 4);
    assert!(p.slides[0].shapes.iter().all(|s| !matches!(s.kind, ShapeKind::Media(_))));
    // Without any ExObjList a reference is nothing.
    let p = crate::import(&file_with(&[], &[shape(2049, &[obj_ref(7)])])).unwrap();
    assert!(!matches!(p.slides[0].shapes[0].kind, ShapeKind::Media(_)));
}

/// The linked clips survive saving as `.pptx` and opening that again.
#[test]
fn linked_media_survive_a_pptx_round_trip() {
    let p = import(&[vec![obj_ref(7)], vec![obj_ref(9)]]);
    let bytes = deckcraft_engine::cmd::file::save_bytes(&p, "pptx").unwrap();
    let back = deckcraft_engine::cmd::file::open_presentation("Media.pptx", &bytes).unwrap();
    let clips: Vec<&MediaClip> = back.slides[0]
        .shapes
        .iter()
        .filter_map(|s| match &s.kind {
            ShapeKind::Media(m) => Some(m),
            _ => None,
        })
        .collect();
    assert_eq!(clips.len(), 2);
    let video = clips.iter().find(|m| m.video).unwrap();
    let audio = clips.iter().find(|m| !m.video).unwrap();
    let link = |m: &MediaClip| back.media(m.media).and_then(|i| i.link.clone()).unwrap_or_default();
    assert!(link(video).ends_with("intro.avi"), "video link {:?}", link(video));
    assert!(link(audio).ends_with("chime.wav"), "audio link {:?}", link(audio));
}
