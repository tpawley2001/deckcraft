//! A sequence started when a clip reaches one of its bookmarks ([MS-PPTX] 2.3.3.13,
//! `p14:bmkTgt` in the condition's `p:tgtEl`, event `onMediaBookmark`) is read as such, not as a
//! click trigger, and is saved again inside `mc:AlternateContent` whose fallback leaves it out.

use std::io::{Cursor, Read};
use std::sync::Arc;

use deckcraft_geom::Xfrm;
use deckcraft_model::anim::{Animation, TriggerEvent};
use deckcraft_model::{MediaClip, Presentation, Shape, ShapeId, ShapeKind, defaults};

/// One slide: a clip with bookmarks "Intro" and "Chorus", a rectangle that enters when the clip
/// reaches "Chorus", and a second rectangle that enters on a click on a button.
fn deck() -> Presentation {
    let mut p = defaults::new_presentation(None);
    let tone = p.add_media("tone.wav", "audio/wav", b"owned-wav-tone".to_vec()).expect("media");
    let mut shapes: Vec<Shape> = ["Clip", "Chorus box", "Click box", "Button"]
        .into_iter()
        .enumerate()
        .map(|(i, name)| Shape {
            id: ShapeId(p.alloc_id().expect("id")),
            name: name.into(),
            xfrm: Some(Xfrm::new(40.0, 40.0 + 100.0 * i as f64, 200.0, 80.0)),
            ..Default::default()
        })
        .collect();
    shapes[0].kind = ShapeKind::Media(MediaClip {
        media: tone,
        video: false,
        bookmarks: vec![("Intro".into(), 1500), ("Chorus".into(), 4200)],
        volume: 1.0,
        ..Default::default()
    });
    let (clip, chorus, click, button) = (shapes[0].id, shapes[1].id, shapes[2].id, shapes[3].id);
    let sl = Arc::make_mut(&mut p.slides[0]);
    sl.shapes = shapes;
    sl.animations.push(Animation {
        shape: chorus,
        trigger: Some(clip),
        trigger_event: TriggerEvent::MediaBookmark,
        trigger_bookmark: Some("Chorus".into()),
        effect: "fade".into(),
        ..Default::default()
    });
    sl.animations.push(Animation { shape: click, trigger: Some(button), effect: "appear".into(), ..Default::default() });
    p
}

fn slide_xml(bytes: &[u8]) -> String {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut s = String::new();
    zip.by_name("ppt/slides/slide1.xml").expect("slide").read_to_string(&mut s).expect("read");
    s
}

fn id_of(p: &Presentation, name: &str) -> ShapeId {
    p.slides[0].shapes.iter().find(|s| s.name == name).unwrap_or_else(|| panic!("{name}")).id
}

/// The text between the first `open` and the following `close`.
fn between<'a>(xml: &'a str, open: &str, close: &str) -> &'a str {
    let a = xml.find(open).unwrap_or_else(|| panic!("{open} in {xml}"));
    let b = a + xml[a..].find(close).unwrap_or_else(|| panic!("{close} in {xml}"));
    &xml[a..b]
}

#[test]
fn bookmark_trigger_is_read() {
    let q = deckcraft_pptx::import(&deckcraft_pptx::export(&deck()).expect("export")).expect("import");
    let anims = &q.slides[0].animations;
    assert_eq!(anims.len(), 2);
    let chorus = anims.iter().find(|a| a.shape == id_of(&q, "Chorus box")).expect("bookmark effect");
    assert_eq!(chorus.trigger, Some(id_of(&q, "Clip")));
    assert_eq!(chorus.trigger_event, TriggerEvent::MediaBookmark);
    assert_eq!(chorus.trigger_bookmark.as_deref(), Some("Chorus"));
    let click = anims.iter().find(|a| a.shape == id_of(&q, "Click box")).expect("click effect");
    assert_eq!(click.trigger, Some(id_of(&q, "Button")));
    assert_eq!(click.trigger_event, TriggerEvent::Click);
    assert_eq!(click.trigger_bookmark, None);
}

#[test]
fn bookmark_trigger_is_saved_in_alternate_content() {
    let p = deck();
    let xml = slide_xml(&deckcraft_pptx::export(&p).expect("export"));
    assert_eq!(xml.matches("<p14:bmkTgt").count(), 1, "{xml}");
    let clip_spid = {
        let q = deckcraft_pptx::import(&deckcraft_pptx::export(&p).expect("export")).expect("import");
        id_of(&q, "Clip").0
    };
    let tag = between(&xml, "<p14:bmkTgt", "/>");
    assert!(tag.contains(r#"bmkName="Chorus""#), "{tag}");
    assert!(tag.contains(&format!(r#"spid="{clip_spid}""#)), "the clip's id: {tag}");
    let cond_start = xml[..xml.find("<p14:bmkTgt").expect("bmkTgt")].rfind("<p:cond ").expect("its cond");
    assert!(xml[cond_start..].starts_with(r#"<p:cond evt="onMediaBookmark""#), "{}", &xml[cond_start..]);
    let ac = between(&xml, "<mc:AlternateContent", "</mc:AlternateContent>");
    let choice = between(ac, "<mc:Choice", "</mc:Choice>");
    assert!(choice.contains(r#"Requires="p14""#) && choice.contains("<p:timing") && choice.contains("<p14:bmkTgt"));
    let fallback = between(ac, "<mc:Fallback", "</mc:Fallback>");
    assert!(fallback.contains("<p:timing"), "the fallback keeps the other effects: {fallback}");
    assert!(!fallback.contains("bmkTgt") && !fallback.contains("onMediaBookmark"), "{fallback}");
    assert_eq!(xml.matches("<p:timing").count(), 2, "timing only inside the alternate content");
}

#[test]
fn bookmark_trigger_survives_round_trips() {
    let first = deckcraft_pptx::export(&deck()).expect("export");
    let q1 = deckcraft_pptx::import(&first).expect("import");
    let second = deckcraft_pptx::export(&q1).expect("export");
    let q2 = deckcraft_pptx::import(&second).expect("import");
    assert_eq!(q1.slides[0].animations, q2.slides[0].animations);
    let third = deckcraft_pptx::export(&q2).expect("export");
    let tag = |b: &[u8]| between(&slide_xml(b), "<p14:bmkTgt", "/>").to_string();
    assert_eq!(tag(&second), tag(&first));
    assert_eq!(tag(&third), tag(&second));
}

/// Without bookmark sequences the timing is written as before; with them, the fallback is
/// exactly the timing of the deck without them.
#[test]
fn decks_without_bookmark_triggers_keep_their_timing() {
    let with = deck();
    let mut without = deck();
    Arc::make_mut(&mut without.slides[0]).animations.retain(|a| a.trigger_event != TriggerEvent::MediaBookmark);
    let plain = slide_xml(&deckcraft_pptx::export(&without).expect("export"));
    assert!(!plain.contains("mc:AlternateContent") && !plain.contains("bmkTgt"), "{plain}");
    let plain_timing = between(&plain, "<p:timing", "</p:timing>");
    let xml = slide_xml(&deckcraft_pptx::export(&with).expect("export"));
    let fallback = between(&xml, "<mc:Fallback", "</mc:Fallback>");
    assert_eq!(between(fallback, "<p:timing", "</p:timing>"), plain_timing);
}

#[test]
fn deleting_the_clip_drops_only_its_bookmark_sequence() {
    let mut p = deck();
    let clip = id_of(&p, "Clip");
    Arc::make_mut(&mut p.slides[0]).shapes.retain(|s| s.id != clip);
    let bytes = deckcraft_pptx::export(&p).expect("export");
    let xml = slide_xml(&bytes);
    assert!(!xml.contains("bmkTgt") && !xml.contains("onMediaBookmark") && !xml.contains("mc:AlternateContent"), "{xml}");
    for spid in xml.split(r#"spid=""#).skip(1).filter_map(|r| r.split('"').next()) {
        assert!(xml.contains(&format!(r#"<p:cNvPr id="{spid}""#)), "spid {spid} names a shape on the slide: {xml}");
    }
    let q = deckcraft_pptx::import(&bytes).expect("import");
    let anims = &q.slides[0].animations;
    assert_eq!(anims.len(), 1, "the click effect is kept");
    assert_eq!(anims[0].shape, id_of(&q, "Click box"));
    assert_eq!(anims[0].trigger, Some(id_of(&q, "Button")));
}
