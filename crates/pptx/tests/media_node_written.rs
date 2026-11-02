//! Audio/video playback options live in the slide's timing tree (ECMA-376 Part 1 §19.5.93 `p:video`,
//! §19.5.6 `p:audio`, §19.5.21 `p:cMediaNode`); saving must write that node so they survive.

use std::io::{Cursor, Read};
use std::sync::Arc;

use deckcraft_geom::Xfrm;
use deckcraft_model::{MediaClip, Presentation, ShapeId, ShapeKind, defaults};

fn add_clip(p: &mut Presentation, name: &str, video: bool, set: impl Fn(&mut MediaClip)) {
    let (file, mime) = if video { ("clip.mp4", "video/mp4") } else { ("clip.m4a", "audio/mp4") };
    let media = p.add_media(file, mime, name.as_bytes().to_vec()).expect("media");
    let mut clip = MediaClip { media, video, volume: 1.0, ..Default::default() };
    set(&mut clip);
    let s = deckcraft_model::Shape {
        id: ShapeId(p.alloc_id().expect("id")),
        name: name.into(),
        xfrm: Some(Xfrm::new(40.0, 40.0, 200.0, 100.0)),
        kind: ShapeKind::Media(clip),
        ..Default::default()
    };
    Arc::make_mut(&mut p.slides[0]).shapes.push(s);
}

fn slide_xml(bytes: &[u8]) -> String {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut s = String::new();
    z.by_name("ppt/slides/slide1.xml").expect("slide").read_to_string(&mut s).expect("read");
    s
}

/// The `id` written on the `p:cNvPr` of the shape called `name`.
fn spid(xml: &str, name: &str) -> String {
    let at = xml.find(&format!(r#"name="{name}""#)).expect("shape written");
    let start = xml[..at].rfind("<p:cNvPr").expect("cNvPr");
    let tag = &xml[start..at];
    let i = tag.find(r#" id=""#).expect("id") + 5;
    tag[i..].split('"').next().expect("id value").to_string()
}

/// The `p:{tag}` media node whose target is shape `spid`, as written.
fn node<'a>(xml: &'a str, tag: &str, spid: &str) -> Vec<&'a str> {
    let open = format!("<p:{tag}");
    let close = format!("</p:{tag}>");
    let mut found = vec![];
    let mut rest = xml;
    while let Some(i) = rest.find(&open) {
        let after = &rest[i..];
        // `p:audio` / `p:video` only, not `p:audioCd` or similar.
        if !matches!(after.as_bytes().get(open.len()), Some(b' ' | b'>')) {
            rest = &after[open.len()..];
            continue;
        }
        let end = after.find(&close).expect("closed") + close.len();
        let n = &after[..end];
        if n.contains(&format!(r#"<p:spTgt spid="{spid}"/>"#)) {
            found.push(n);
        }
        rest = &after[end..];
    }
    found
}

fn clips(p: &Presentation) -> Vec<(String, MediaClip)> {
    p.slides[0]
        .shapes
        .iter()
        .filter_map(|s| match &s.kind {
            ShapeKind::Media(m) => Some((s.name.clone(), m.clone())),
            _ => None,
        })
        .collect()
}

#[test]
fn video_options_survive_a_save() {
    let mut p = defaults::new_presentation(None);
    add_clip(&mut p, "ClipV", true, |c| {
        c.volume = 0.8;
        c.loop_play = true;
        c.hide_while_not_playing = true;
        c.full_screen = true;
    });
    let bytes = deckcraft_pptx::export(&p).expect("export");
    let xml = slide_xml(&bytes);
    let id = spid(&xml, "ClipV");
    let n = node(&xml, "video", &id);
    assert_eq!(n.len(), 1, "one media node for the video: {xml}");
    let n = n[0];
    for want in [r#"fullScrn="1""#, r#"vol="80000""#, r#"showWhenStopped="0""#, r#"repeatCount="indefinite""#, "<p:cMediaNode"] {
        assert!(n.contains(want), "{want} missing in {n}");
    }
    assert!(!n.contains("mute="), "{n}");
    let q = deckcraft_pptx::import(&bytes).expect("import");
    let c = &clips(&q)[0].1;
    assert_eq!((c.volume, c.loop_play, c.hide_while_not_playing, c.full_screen), (0.8, true, true, true));
}

#[test]
fn muted_audio_stays_muted_and_plain_audio_keeps_full_volume() {
    let mut p = defaults::new_presentation(None);
    add_clip(&mut p, "Muted", false, |c| c.volume = 0.0);
    add_clip(&mut p, "Plain", false, |_| {});
    let bytes = deckcraft_pptx::export(&p).expect("export");
    let xml = slide_xml(&bytes);
    let muted = node(&xml, "audio", &spid(&xml, "Muted"));
    assert_eq!(muted.len(), 1, "{xml}");
    assert!(muted[0].contains(r#"mute="1""#), "{}", muted[0]);
    let plain = node(&xml, "audio", &spid(&xml, "Plain"));
    assert_eq!(plain.len(), 1, "{xml}");
    let plain = plain[0];
    assert!(plain.contains(r#"vol="100000""#), "{plain}");
    for absent in ["mute=", "showWhenStopped=", "repeatCount=", "fullScrn="] {
        assert!(!plain.contains(absent), "{absent} in {plain}");
    }
    // Media nodes hang off the slide's root time node, even with no animations on the slide.
    assert!(xml.contains(r#"nodeType="tmRoot""#), "{xml}");
    let q = deckcraft_pptx::import(&bytes).expect("import");
    let got: Vec<(String, f64, bool, bool)> = clips(&q).into_iter().map(|(n, c)| (n, c.volume, c.loop_play, c.hide_while_not_playing)).collect();
    assert_eq!(got, vec![("Muted".into(), 0.0, false, false), ("Plain".into(), 1.0, false, false)]);
}

#[test]
fn time_node_ids_are_unique_on_the_slide() {
    let mut p = defaults::new_presentation(None);
    add_clip(&mut p, "A", true, |_| {});
    add_clip(&mut p, "B", false, |c| c.loop_play = true);
    let xml = slide_xml(&deckcraft_pptx::export(&p).expect("export"));
    let mut ids = vec![];
    let mut rest = xml.as_str();
    while let Some(i) = rest.find("<p:cTn ") {
        let tag = &rest[i..i + rest[i..].find('>').expect("tag end")];
        if let Some(j) = tag.find(r#" id=""#) {
            ids.push(tag[j + 5..].split('"').next().expect("id").to_string());
        }
        rest = &rest[i + 6..];
    }
    assert!(ids.len() >= 3, "root + two media nodes: {xml}");
    let mut sorted = ids.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(sorted.len(), ids.len(), "duplicate cTn ids {ids:?}");
}

#[test]
fn slide_without_media_or_animation_has_no_timing() {
    let p = defaults::new_presentation(None);
    let xml = slide_xml(&deckcraft_pptx::export(&p).expect("export"));
    assert!(!xml.contains("<p:timing"), "{xml}");
}
