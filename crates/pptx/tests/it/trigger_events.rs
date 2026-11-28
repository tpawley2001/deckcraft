//! An interactive sequence starts on its condition's event (`p:cond@evt`, ECMA-376 Part 1 §19.5.25,
//! ST_TLTriggerEvent): a sequence started when a media shape begins playing is not a click trigger,
//! and the event survives a save.

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_geom::Xfrm;
use deckcraft_model::anim::{Animation, TriggerEvent};
use deckcraft_model::{Presentation, Shape, ShapeId, defaults};

/// A deck with a "Media" shape (trigger) and a "Content" shape animated by a click on it.
fn deck() -> Presentation {
    let mut p = defaults::new_presentation(None);
    let shapes: Vec<_> = ["Media", "Content"]
        .into_iter()
        .enumerate()
        .map(|(i, name)| Shape {
            id: ShapeId(p.alloc_id().expect("id")),
            name: name.into(),
            xfrm: Some(Xfrm::new(40.0, 40.0 + 120.0 * i as f64, 200.0, 100.0)),
            ..Default::default()
        })
        .collect();
    let (media, content) = (shapes[0].id, shapes[1].id);
    let sl = Arc::make_mut(&mut p.slides[0]);
    sl.shapes = shapes;
    sl.animations.push(Animation { shape: content, trigger: Some(media), effect: "appear".into(), ..Default::default() });
    p
}

fn rewrite_slide(bytes: &[u8], f: impl Fn(&str) -> String) -> Vec<u8> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..zip.len() {
        let mut e = zip.by_index(i).expect("entry");
        let name = e.name().to_string();
        let mut d = vec![];
        e.read_to_end(&mut d).expect("read");
        if name == "ppt/slides/slide1.xml" {
            d = f(&String::from_utf8(d).expect("utf8")).into_bytes();
        }
        out.start_file(&name, zip::write::SimpleFileOptions::default()).expect("start");
        out.write_all(&d).expect("write");
    }
    out.finish().expect("finish").into_inner()
}

fn slide_xml(bytes: &[u8]) -> String {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut s = String::new();
    zip.by_name("ppt/slides/slide1.xml").expect("slide").read_to_string(&mut s).expect("read");
    s
}

/// The saved deck with the interactive sequence's trigger condition rewritten to `cond` (the
/// `<p:cond ...>` start tag attributes, e.g. `evt="onBegin" delay="0"`).
fn file_with_cond(cond: &str) -> Vec<u8> {
    let bytes = deckcraft_pptx::export(&deck()).expect("export");
    rewrite_slide(&bytes, |xml| {
        let n = xml.matches(r#"<p:cond evt="onClick" delay="0"><p:tgtEl><p:spTgt"#).count();
        assert_eq!(n, 1, "the exported deck has one click-trigger condition: {xml}");
        xml.replacen(r#"<p:cond evt="onClick" delay="0"><p:tgtEl><p:spTgt"#, &format!("<p:cond {cond}><p:tgtEl><p:spTgt"), 1)
    })
}

/// The trigger condition of the saved deck's interactive sequence: its `evt` (None when absent).
fn saved_trigger_evt(bytes: &[u8]) -> Option<String> {
    let xml = slide_xml(bytes);
    let seq = xml.find(r#"nodeType="interactiveSeq""#).expect("interactive sequence written");
    let cond = seq + xml[seq..].find("<p:cond").expect("trigger condition");
    let tag = &xml[cond..cond + xml[cond..].find('>').expect("tag end")];
    assert!(xml[cond..].find("<p:spTgt") < xml[cond..].find("</p:cond>"), "trigger condition keeps its spTgt: {tag}");
    tag.split("evt=\"").nth(1).map(|r| r[..r.find('"').expect("quote")].to_string())
}

#[test]
fn trigger_event_is_read_and_saved() {
    let cases: [(&str, TriggerEvent, &str); 4] = [
        (r#"evt="onClick" delay="0""#, TriggerEvent::Click, "onClick"),
        (r#"evt="onBegin" delay="0""#, TriggerEvent::MediaBegin, "onBegin"),
        (r#"evt="onStopAudio" delay="0""#, TriggerEvent::StopAudio, "onStopAudio"),
        (r#"delay="0""#, TriggerEvent::Click, "onClick"),
    ];
    for (cond, event, saved) in cases {
        let q = deckcraft_pptx::import(&file_with_cond(cond)).expect("import");
        let media = q.slides[0].shapes.iter().find(|s| s.name == "Media").expect("media shape").id;
        let anims = &q.slides[0].animations;
        assert_eq!(anims.len(), 1, "{cond}");
        assert_eq!(anims[0].trigger, Some(media), "{cond}: the sequence's trigger shape");
        assert_eq!(anims[0].trigger_event, event, "{cond}: the sequence's trigger event");
        let out = deckcraft_pptx::export(&q).expect("export");
        assert_eq!(saved_trigger_evt(&out).as_deref(), Some(saved), "{cond}: saved trigger event");
    }
}

#[test]
fn click_and_media_begin_sequences_on_one_shape_stay_separate() {
    let mut p = deck();
    let (media, content) = (p.slides[0].shapes[0].id, p.slides[0].shapes[1].id);
    Arc::make_mut(&mut p.slides[0]).animations.push(Animation {
        shape: content,
        trigger: Some(media),
        trigger_event: TriggerEvent::MediaBegin,
        effect: "fade".into(),
        ..Default::default()
    });
    let bytes = deckcraft_pptx::export(&p).expect("export");
    let xml = slide_xml(&bytes);
    assert_eq!(xml.matches(r#"nodeType="interactiveSeq""#).count(), 2, "one sequence per (shape, event)");
    assert_eq!(xml.matches(r#"<p:cond evt="onBegin" delay="0"><p:tgtEl><p:spTgt"#).count(), 1);
    let q = deckcraft_pptx::import(&bytes).expect("import");
    let mut got: Vec<_> = q.slides[0].animations.iter().map(|a| (a.effect.clone(), a.trigger_event)).collect();
    got.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(got, vec![("appear".to_string(), TriggerEvent::Click), ("fade".to_string(), TriggerEvent::MediaBegin)]);
}
