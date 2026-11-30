//! Pulse and Wave written to PPTX scale out and come back (`autoRev`), so PowerPoint does not leave the
//! shape enlarged; Underline and Bold Flash write text-style `p:set`s (ECMA-376 Part 1 §19.5.66,
//! attribute names §19.5.4), not a scale. All four read back as the same effect.

use std::io::{Cursor, Read};
use std::sync::Arc;

use deckcraft_geom::Xfrm;
use deckcraft_model::anim::{AnimClass, Animation};
use deckcraft_model::{Presentation, Shape, ShapeId, defaults};

fn deck(effect: &str, dur: u32, amount: Option<f64>) -> Presentation {
    let mut p = defaults::new_presentation(None);
    let id = ShapeId(p.alloc_id().expect("id"));
    let sl = Arc::make_mut(&mut p.slides[0]);
    sl.shapes = vec![Shape { id, name: "Box".into(), xfrm: Some(Xfrm::new(100.0, 100.0, 200.0, 100.0)), ..Default::default() }];
    sl.animations = vec![Animation { shape: id, class: AnimClass::Emphasis, effect: effect.into(), duration_ms: dur, amount, ..Default::default() }];
    p
}

fn slide_xml(bytes: &[u8]) -> String {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut s = String::new();
    zip.by_name("ppt/slides/slide1.xml").expect("slide").read_to_string(&mut s).expect("read");
    s
}

/// The effect's behaviour list: from the `p:cTn` with this presetID to the end of its `p:childTnLst`.
fn effect_block(xml: &str, preset: u32) -> String {
    let key = format!("presetID=\"{preset}\"");
    let at = xml.find(&key).unwrap_or_else(|| panic!("presetID {preset} not written:\n{xml}"));
    let rest = &xml[at..];
    let end = rest.find("</p:childTnLst>").expect("childTnLst end");
    rest[..end].to_string()
}

/// The first `<p:cTn …>` start tag after `from` in `block`.
fn ctn_after<'a>(block: &'a str, from: &str) -> &'a str {
    let at = block.find(from).unwrap_or_else(|| panic!("no {from} in\n{block}"));
    let rest = &block[at..];
    let c = rest.find("<p:cTn ").expect("cTn");
    let tag = &rest[c..];
    &tag[..tag.find('>').expect("tag end")]
}

fn written(effect: &str, preset: u32, dur: u32, amount: Option<f64>) -> (String, Presentation) {
    let bytes = deckcraft_pptx::export(&deck(effect, dur, amount)).expect("export");
    let block = effect_block(&slide_xml(&bytes), preset);
    let back = deckcraft_pptx::import(&bytes).expect("import");
    (block, back)
}

fn reads_back(back: &Presentation, effect: &str, dur: u32) -> Animation {
    let a = back.slides[0].animations.first().expect("animation read back").clone();
    assert_eq!((a.class, a.effect.as_str(), a.option.as_str(), a.duration_ms), (AnimClass::Emphasis, effect, "", dur));
    a
}

#[test]
fn pulse_scales_out_and_back() {
    let (b, back) = written("pulse", 26, 500, None);
    assert_eq!(b.matches("<p:animScale").count(), 1, "one scale:\n{b}");
    assert!(b.contains("<p:by x=\"105000\" y=\"105000\""), "Pulse scales by 105%:\n{b}");
    let ctn = ctn_after(&b, "<p:animScale");
    assert!(ctn.contains("autoRev=\"1\""), "Pulse must come back to size: {ctn}");
    assert!(ctn.contains("dur=\"500\""), "{ctn}");
    reads_back(&back, "pulse", 500);
}

#[test]
fn wave_scales_out_and_back_and_keeps_a_set_amount() {
    let (b, back) = written("wave", 34, 500, None);
    assert!(b.contains("<p:by x=\"110000\" y=\"110000\""), "Wave scales by 110%:\n{b}");
    assert!(ctn_after(&b, "<p:animScale").contains("autoRev=\"1\""), "Wave must come back to size:\n{b}");
    reads_back(&back, "wave", 500);

    let (b, back) = written("wave", 34, 800, Some(1.25));
    assert!(b.contains("<p:by x=\"125000\" y=\"125000\""), "a set amount is kept:\n{b}");
    assert!(ctn_after(&b, "<p:animScale").contains("autoRev=\"1\""), "{b}");
    let a = reads_back(&back, "wave", 800);
    assert!(a.amount.is_some_and(|v| (v - 1.25).abs() < 1e-6), "amount read back: {:?}", a.amount);
}

#[test]
fn underline_sets_the_text_underline_not_a_scale() {
    let (b, back) = written("underline", 18, 500, None);
    assert!(!b.contains("<p:animScale"), "Underline must not scale:\n{b}");
    assert!(b.contains("<p:set>") || b.contains("<p:set "), "Underline is a p:set:\n{b}");
    assert!(b.contains("<p:attrName>style.textDecorationUnderline</p:attrName>"), "{b}");
    assert!(b.contains("<p:strVal val=\"true\""), "{b}");
    assert!(b.contains("override=\"childStyle\""), "{b}");
    let set = &b[b.rfind("<p:set").expect("set")..];
    assert!(ctn_after(set, "<p:set").contains("fill=\"hold\""), "underline stays:\n{set}");
    reads_back(&back, "underline", 500);
}

#[test]
fn bold_flash_sets_bold_for_its_duration_then_lets_go() {
    let (b, back) = written("boldFlash", 10, 2000, None);
    assert!(!b.contains("<p:animScale"), "Bold Flash must not scale:\n{b}");
    assert!(b.contains("<p:attrName>style.fontWeight</p:attrName>"), "{b}");
    assert!(b.contains("<p:strVal val=\"bold\""), "{b}");
    assert!(b.contains("override=\"childStyle\""), "{b}");
    let set = &b[b.rfind("<p:set").expect("set")..];
    let ctn = ctn_after(set, "<p:set");
    assert!(ctn.contains("fill=\"remove\"") && ctn.contains("dur=\"2000\""), "bold for 2 s, then back: {ctn}");
    reads_back(&back, "boldFlash", 2000);
}

#[test]
fn grow_shrink_is_unchanged() {
    let (b, back) = written("growShrink", 6, 2000, None);
    assert!(b.contains("<p:by x=\"150000\" y=\"150000\""), "{b}");
    assert!(!ctn_after(&b, "<p:animScale").contains("autoRev"), "Grow/Shrink holds its size:\n{b}");
    reads_back(&back, "growShrink", 2000);
}
