//! A media shape's timing node (`p:audio`/`p:video` > `p:cMediaNode` > `p:cTn`, ECMA-376 Part 1 §19.5.21,
//! §19.5.33) carries the end conditions PowerPoint writes (`p:endCondLst`, §19.5.36): every audio node ends
//! on `onStopAudio`; a clip that stops when the slide changes also ends on `onNext` and `onPrev`; a video
//! that doesn't has no end conditions (measured on PowerPoint-saved decks).

use std::io::{Cursor, Read};
use std::sync::Arc;

use deckcraft_geom::Xfrm;
use deckcraft_model::{MediaClip, Presentation, ShapeId, ShapeKind, defaults};

fn deck(video: bool, end_on_slide_change: bool) -> Vec<u8> {
    let mut p = defaults::new_presentation(None);
    let (file, mime) = if video { ("clip.mp4", "video/mp4") } else { ("clip.m4a", "audio/mp4") };
    let media = p.add_media(file, mime, b"media".to_vec()).expect("media");
    let clip = MediaClip { media, video, volume: 1.0, end_on_slide_change, ..Default::default() };
    let s = deckcraft_model::Shape {
        id: ShapeId(p.alloc_id().expect("id")),
        name: "Clip".into(),
        xfrm: Some(Xfrm::new(40.0, 40.0, 200.0, 100.0)),
        kind: ShapeKind::Media(clip),
        ..Default::default()
    };
    Arc::make_mut(&mut p.slides[0]).shapes.push(s);
    deckcraft_pptx::export(&p).expect("export")
}

fn slide_xml(bytes: &[u8]) -> String {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut s = String::new();
    z.by_name("ppt/slides/slide1.xml").expect("slide").read_to_string(&mut s).expect("read");
    s
}

/// The `evt` values of the end conditions inside the written `p:{tag}` media node, in order;
/// `None` when the node has no `p:endCondLst`.
fn end_events(xml: &str, tag: &str) -> Option<Vec<String>> {
    let open = format!("<p:{tag}");
    let start = xml
        .match_indices(&open)
        .map(|(i, _)| i)
        .find(|&i| matches!(xml.as_bytes().get(i + open.len()), Some(b' ' | b'>')))
        .expect("media node written");
    let node = &xml[start..start + xml[start..].find(&format!("</p:{tag}>")).expect("closed")];
    let list = &node[node.find("<p:endCondLst>")?..];
    let list = &list[..list.find("</p:endCondLst>").expect("endCondLst closed")];
    let conds: Vec<&str> = list.split("<p:cond ").skip(1).collect();
    for c in &conds {
        assert!(c.contains(r#"delay="0""#), "cond delay 0: {c}");
        assert!(c.contains("<p:sldTgt/>"), "cond targets the slide: {c}");
    }
    Some(conds.iter().map(|c| c.split(r#"evt=""#).nth(1).and_then(|r| r.split('"').next()).unwrap_or("").to_string()).collect())
}

fn clip(p: &Presentation) -> MediaClip {
    p.slides[0]
        .shapes
        .iter()
        .find_map(|s| match &s.kind {
            ShapeKind::Media(m) => Some(m.clone()),
            _ => None,
        })
        .expect("media shape")
}

#[test]
fn audio_ends_on_stop_audio() {
    assert_eq!(end_events(&slide_xml(&deck(false, false)), "audio"), Some(vec!["onStopAudio".to_string()]));
}

#[test]
fn audio_that_stops_on_slide_change_ends_on_next_prev_and_stop_audio() {
    let want: Vec<String> = ["onNext", "onPrev", "onStopAudio"].map(String::from).to_vec();
    assert_eq!(end_events(&slide_xml(&deck(false, true)), "audio"), Some(want));
}

#[test]
fn video_without_slide_change_stop_has_no_end_conditions() {
    assert_eq!(end_events(&slide_xml(&deck(true, false)), "video"), None);
}

#[test]
fn stop_on_slide_change_survives_a_round_trip() {
    for video in [false, true] {
        let back = deckcraft_pptx::import(&deck(video, true)).expect("import");
        assert!(clip(&back).end_on_slide_change, "video={video}: flag read back");
        let tag = if video { "video" } else { "audio" };
        let ev = end_events(&slide_xml(&deckcraft_pptx::export(&back).expect("export")), tag).expect("endCondLst");
        assert_eq!(&ev[..2], ["onNext", "onPrev"], "video={video}");
    }
    let back = deckcraft_pptx::import(&deck(false, false)).expect("import");
    assert!(!clip(&back).end_on_slide_change);
}
