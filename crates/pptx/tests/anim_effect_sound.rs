//! The sound an animation effect plays (Effect Options > Sound) lives in the effect node's
//! `p:subTnLst` as `p:audio/p:cMediaNode` with a `p:sndTgt` (ECMA-376 Part 1 §19.5.83, §19.5.2,
//! §19.5.73). It is read into `Animation::sound`, kept on save, and written the same way for an
//! animation given a sound in the model.

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_geom::Xfrm;
use deckcraft_model::anim::{AnimClass, Animation, Transition};
use deckcraft_model::{LayoutType, Presentation, Shape, ShapeId, defaults};

/// A tiny 8 kHz mono 16-bit WAV of `n` silent samples.
fn wav(n: u32) -> Vec<u8> {
    let mut v = Vec::new();
    v.extend_from_slice(b"RIFF");
    v.extend_from_slice(&(36 + n * 2).to_le_bytes());
    v.extend_from_slice(b"WAVEfmt ");
    v.extend_from_slice(&16u32.to_le_bytes());
    v.extend_from_slice(&1u16.to_le_bytes());
    v.extend_from_slice(&1u16.to_le_bytes());
    v.extend_from_slice(&8000u32.to_le_bytes());
    v.extend_from_slice(&16000u32.to_le_bytes());
    v.extend_from_slice(&2u16.to_le_bytes());
    v.extend_from_slice(&16u16.to_le_bytes());
    v.extend_from_slice(b"data");
    v.extend_from_slice(&(n * 2).to_le_bytes());
    v.resize(v.len() + n as usize * 2, 0);
    v
}

const SAMPLES: u32 = 700;

/// A blank slide with one shape "Box"; `with_transition_sound` embeds camera.wav as the slide
/// transition's sound (only to get an audio part and relationship into the package).
fn presentation(with_transition_sound: bool) -> (Presentation, ShapeId, deckcraft_model::MediaId) {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let mut slide = defaults::new_slide(&mut p, layout).expect("slide");
    let id = ShapeId(p.alloc_id().expect("id"));
    slide.shapes.push(Shape { id, name: "Box".into(), xfrm: Some(Xfrm::new(100.0, 100.0, 200.0, 100.0)), ..Default::default() });
    let m = p.add_media("camera.wav", "audio/wav", wav(SAMPLES)).expect("media");
    if with_transition_sound {
        slide.transition = Some(Transition { kind: "fade".into(), sound: Some(m), ..Default::default() });
    }
    p.slides.push(Arc::new(slide));
    (p, id, m)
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
            d = f(&String::from_utf8(d).unwrap()).into_bytes();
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

fn attr<'a>(xml: &'a str, after: &str, name: &str) -> &'a str {
    let at = xml.find(after).unwrap_or_else(|| panic!("{after} missing in {xml}"));
    let rest = &xml[at..];
    let a = rest.find(&format!("{name}=\"")).expect("attribute") + name.len() + 2;
    &rest[a..a + rest[a..].find('"').unwrap()]
}

/// PowerPoint's form: a click Fade entrance on "Box" with camera.wav in the effect's `p:subTnLst`.
fn powerpoint_deck() -> Vec<u8> {
    let (p, _, _) = presentation(true);
    let bytes = deckcraft_pptx::export(&p).expect("export");
    rewrite_slide(&bytes, |xml| {
        let rid = attr(xml, "<p:snd ", "r:embed").to_string();
        let spid = {
            let at = xml.find("name=\"Box\"").expect("Box");
            let id_at = xml[..at].rfind("id=\"").expect("cNvPr id") + 4;
            xml[id_at..id_at + xml[id_at..].find('"').unwrap()].to_string()
        };
        // Drop the transition (and any AlternateContent wrapping it); keep its relationship.
        let mut x = xml.to_string();
        let t0 = x.find("<p:transition").expect("transition written");
        let t1 = x.find("</p:transition>").expect("transition closed") + "</p:transition>".len();
        let (t0, t1) = match (x[..t0].rfind("<mc:AlternateContent"), x[t1..].find("</mc:AlternateContent>")) {
            (Some(a), Some(b)) if !x[a..t0].contains("</mc:AlternateContent>") => (a, t1 + b + "</mc:AlternateContent>".len()),
            _ => (t0, t1),
        };
        x.replace_range(t0..t1, "");
        assert!(!x.contains("<p:snd "), "transition sound removed: {x}");
        let timing = format!(
            r#"<p:timing><p:tnLst><p:par><p:cTn id="1" dur="indefinite" restart="never" nodeType="tmRoot"><p:childTnLst><p:seq concurrent="1" nextAc="seek"><p:cTn id="2" dur="indefinite" nodeType="mainSeq"><p:childTnLst><p:par><p:cTn id="3" fill="hold"><p:stCondLst><p:cond delay="indefinite"/></p:stCondLst><p:childTnLst><p:par><p:cTn id="4" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:par><p:cTn id="5" presetID="10" presetClass="entr" presetSubtype="0" fill="hold" nodeType="clickEffect"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:set><p:cBhvr><p:cTn id="6" dur="1" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst></p:cTn><p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl><p:attrNameLst><p:attrName>style.visibility</p:attrName></p:attrNameLst></p:cBhvr><p:to><p:strVal val="visible"/></p:to></p:set><p:animEffect transition="in" filter="fade"><p:cBhvr><p:cTn id="7" dur="500"/><p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl></p:cBhvr></p:animEffect></p:childTnLst><p:subTnLst><p:audio><p:cMediaNode><p:cTn display="0" masterRel="sameClick"><p:stCondLst><p:cond evt="begin" delay="0"><p:tn val="5"/></p:cond></p:stCondLst><p:endCondLst><p:cond evt="onStopAudio" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:endCondLst></p:cTn><p:tgtEl><p:sndTgt r:embed="{rid}" name="camera.wav" builtIn="1"/></p:tgtEl></p:cMediaNode></p:audio></p:subTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn><p:prevCondLst><p:cond evt="onPrev" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:prevCondLst><p:nextCondLst><p:cond evt="onNext" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:nextCondLst></p:seq></p:childTnLst></p:cTn></p:par></p:tnLst></p:timing>"#
        );
        match x.find("<p:extLst>") {
            Some(i) if i > x.find("</p:cSld>").unwrap_or(0) => format!("{}{timing}{}", &x[..i], &x[i..]),
            _ => x.replacen("</p:sld>", &format!("{timing}</p:sld>"), 1),
        }
    })
}

/// The one animation's sound on slide 1, as (media name, data length).
fn effect_sound(p: &Presentation) -> Option<(String, usize)> {
    let s = &p.slides[0];
    assert_eq!(s.animations.len(), 1, "{:?}", s.animations);
    let m = s.animations[0].sound?;
    p.media(m).map(|i| (i.name.clone(), i.data.len()))
}

/// `p:subTnLst` with one `p:audio` whose `p:sndTgt` names camera.wav and whose `p:tn` points at
/// the effect's own `p:cTn`.
fn assert_written_as_powerpoint_does(xml: &str) {
    let sub = &xml[xml.find("<p:subTnLst>").unwrap_or_else(|| panic!("no p:subTnLst in {xml}"))..];
    let sub = &sub[..sub.find("</p:subTnLst>").expect("closed") + "</p:subTnLst>".len()];
    assert!(sub.contains("<p:audio>") && sub.contains("<p:cMediaNode"), "{sub}");
    assert_eq!(attr(sub, "<p:sndTgt ", "name"), "camera.wav", "{sub}");
    let tn = attr(sub, "<p:tn ", "val");
    let effect = &xml[..xml.find("<p:subTnLst>").unwrap()];
    let effect_ctn = effect.rfind("presetClass=").map(|i| &effect[..i]).and_then(|e| e.rfind("<p:cTn ")).map(|i| &effect[i..]).expect("effect cTn");
    assert_eq!(attr(effect_ctn, "<p:cTn ", "id"), tn, "p:tn must point at the effect node");
    assert_eq!(xml.matches("<p:subTnLst>").count(), 1, "{xml}");
}

#[test]
fn powerpoint_effect_sound_is_read() {
    let p = deckcraft_pptx::import(&powerpoint_deck()).expect("import");
    assert_eq!(effect_sound(&p), Some(("camera.wav".into(), wav(SAMPLES).len())));
    assert!(p.slides[0].transition.as_ref().is_none_or(|t| t.sound.is_none()), "the effect sound is not a transition sound");
}

#[test]
fn effect_sound_survives_two_saves() {
    let p = deckcraft_pptx::import(&powerpoint_deck()).expect("import");
    let once = deckcraft_pptx::export(&p).expect("export");
    assert_written_as_powerpoint_does(&slide_xml(&once));
    let back = deckcraft_pptx::import(&once).expect("reimport");
    assert_eq!(effect_sound(&back), Some(("camera.wav".into(), wav(SAMPLES).len())));
    let twice = deckcraft_pptx::export(&back).expect("export 2");
    assert_written_as_powerpoint_does(&slide_xml(&twice));
    assert_eq!(effect_sound(&deckcraft_pptx::import(&twice).expect("reimport 2")), Some(("camera.wav".into(), wav(SAMPLES).len())));
}

#[test]
fn sound_set_in_the_model_is_written_in_sub_time_nodes() {
    let (mut p, shape, m) = presentation(false);
    let slide = Arc::make_mut(&mut p.slides[0]);
    slide.animations.push(Animation { shape, class: AnimClass::Entrance, effect: "fade".into(), sound: Some(m), ..Default::default() });
    let bytes = deckcraft_pptx::export(&p).expect("export");
    assert_written_as_powerpoint_does(&slide_xml(&bytes));
    let back = deckcraft_pptx::import(&bytes).expect("import");
    assert_eq!(effect_sound(&back), Some(("camera.wav".into(), wav(SAMPLES).len())));
}
