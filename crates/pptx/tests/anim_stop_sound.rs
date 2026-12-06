//! Stop Previous Sound on an animation effect (Effect Options > Sound > [Stop Previous Sound]):
//! `Animation::stop_sound` is written as a command behaviour that fires the slide's stop-audio event
//! (`p:cmd type="evt" cmd="onstopaudio"` on `p:sldTgt`, ECMA-376 Part 1 §19.5.17; [MS-PPT] names
//! the event "onstopaudio"), read back from it, and written once on every round trip.
//! The flag is read through the serialized model (`stopSound`), so this file compiles on its own.

use std::io::{Cursor, Read};
use std::sync::Arc;

use deckcraft_geom::Xfrm;
use deckcraft_model::anim::{AnimClass, Animation};
use deckcraft_model::{LayoutType, Presentation, Shape, ShapeId, defaults};

/// A blank slide with one shape "Box" and a click Fade entrance on it, `stop_sound` as given.
fn presentation(stop: bool) -> Presentation {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let mut slide = defaults::new_slide(&mut p, layout).expect("slide");
    let id = ShapeId(p.alloc_id().expect("id"));
    slide.shapes.push(Shape { id, name: "Box".into(), xfrm: Some(Xfrm::new(100.0, 100.0, 200.0, 100.0)), ..Default::default() });
    let base = Animation { shape: id, class: AnimClass::Entrance, effect: "fade".into(), ..Default::default() };
    let mut v = serde_json::to_value(&base).expect("to json");
    v["stopSound"] = serde_json::Value::Bool(stop);
    slide.animations.push(serde_json::from_value(v).expect("from json"));
    p.slides.push(Arc::new(slide));
    p
}

fn slide_xml(bytes: &[u8]) -> String {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut s = String::new();
    zip.by_name("ppt/slides/slide1.xml").expect("slide").read_to_string(&mut s).expect("read");
    s
}

/// The `p:cmd` elements whose `cmd` is onstopaudio (any case), as their XML up to `</p:cmd>`.
fn stop_commands(xml: &str) -> Vec<&str> {
    let lower = xml.to_ascii_lowercase();
    let mut out = vec![];
    let mut from = 0;
    while let Some(at) = lower[from..].find("<p:cmd ") {
        let start = from + at;
        let end = lower[start..].find("</p:cmd>").map_or(lower.len(), |e| start + e + "</p:cmd>".len());
        if lower[start..end].contains("cmd=\"onstopaudio\"") {
            out.push(&xml[start..end]);
        }
        from = end;
    }
    out
}

fn stop_sound(p: &Presentation) -> bool {
    let a = &p.slides[0].animations;
    assert_eq!(a.len(), 1, "{a:?}");
    serde_json::to_value(&a[0]).expect("json").get("stopSound").and_then(|v| v.as_bool()).unwrap_or(false)
}

#[test]
fn stop_previous_sound_is_written_as_the_stop_audio_event() {
    let bytes = deckcraft_pptx::export(&presentation(true)).expect("export");
    let xml = slide_xml(&bytes);
    let cmds = stop_commands(&xml);
    assert_eq!(cmds.len(), 1, "one onstopaudio command: {xml}");
    assert!(cmds[0].contains("type=\"evt\""), "{}", cmds[0]);
    assert!(cmds[0].contains("<p:sldTgt"), "targets the slide: {}", cmds[0]);
}

#[test]
fn stop_previous_sound_reads_back() {
    let bytes = deckcraft_pptx::export(&presentation(true)).expect("export");
    let back = deckcraft_pptx::import(&bytes).expect("import");
    assert!(stop_sound(&back), "stop_sound lost on reopen");
}

#[test]
fn stop_previous_sound_is_written_once_on_every_round_trip() {
    let mut bytes = deckcraft_pptx::export(&presentation(true)).expect("export");
    for round in 0..2 {
        let back = deckcraft_pptx::import(&bytes).expect("import");
        assert!(stop_sound(&back), "round {round}");
        bytes = deckcraft_pptx::export(&back).expect("re-export");
        assert_eq!(stop_commands(&slide_xml(&bytes)).len(), 1, "round {round}");
    }
}

/// Guard: an effect without it writes no stop-audio command and reads back without it.
#[test]
fn no_stop_previous_sound_writes_no_command() {
    let bytes = deckcraft_pptx::export(&presentation(false)).expect("export");
    assert!(stop_commands(&slide_xml(&bytes)).is_empty());
    assert!(!stop_sound(&deckcraft_pptx::import(&bytes).expect("import")));
}
