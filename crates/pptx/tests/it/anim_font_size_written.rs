//! Change Font Size written to PPTX animates the text's font size (ECMA-376 Part 1 §19.5.1 `p:anim` on
//! `style.fontSize`, attribute names §19.5.4), not a scale of the whole shape, and reads back unchanged.

use std::io::{Cursor, Read};
use std::sync::Arc;

use deckcraft_geom::Xfrm;
use deckcraft_model::anim::{AnimClass, Animation};
use deckcraft_model::{Presentation, Shape, ShapeId, defaults};

fn deck(option: &str, dur: u32, amount: Option<f64>) -> Presentation {
    let mut p = defaults::new_presentation(None);
    let id = ShapeId(p.alloc_id().expect("id"));
    let sl = Arc::make_mut(&mut p.slides[0]);
    sl.shapes = vec![Shape { id, name: "Box".into(), xfrm: Some(Xfrm::new(100.0, 100.0, 200.0, 100.0)), ..Default::default() }];
    sl.animations = vec![Animation {
        shape: id,
        class: AnimClass::Emphasis,
        effect: "changeFontSize".into(),
        option: option.into(),
        duration_ms: dur,
        amount,
        ..Default::default()
    }];
    p
}

fn slide_xml(bytes: &[u8]) -> String {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut s = String::new();
    zip.by_name("ppt/slides/slide1.xml").expect("slide").read_to_string(&mut s).expect("read");
    s
}

/// The effect's behaviour list: from the `p:cTn` with presetID 4 to the end of its `p:childTnLst`.
fn effect_block(xml: &str) -> String {
    let at = xml.find("presetID=\"4\"").unwrap_or_else(|| panic!("presetID 4 not written:\n{xml}"));
    let rest = &xml[at..];
    let end = rest.find("</p:childTnLst>").expect("childTnLst end");
    rest[..end].to_string()
}

/// The `<p:anim …>` start tag in `block`.
fn anim_tag(block: &str) -> &str {
    let at = block.find("<p:anim ").unwrap_or_else(|| panic!("no p:anim in\n{block}"));
    let tag = &block[at..];
    &tag[..tag.find('>').expect("tag end")]
}

fn written(option: &str, dur: u32, amount: Option<f64>) -> (String, Animation) {
    let bytes = deckcraft_pptx::export(&deck(option, dur, amount)).expect("export");
    let block = effect_block(&slide_xml(&bytes));
    let back = deckcraft_pptx::import(&bytes).expect("import");
    let a = back.slides[0].animations.first().expect("animation read back").clone();
    assert_eq!((a.class, a.effect.as_str(), a.duration_ms), (AnimClass::Emphasis, "changeFontSize", dur));
    (block, a)
}

fn assert_font_size(block: &str, to: &str) {
    assert!(!block.contains("<p:animScale"), "Change Font Size must not scale the shape:\n{block}");
    assert_eq!(block.matches("<p:anim ").count(), 1, "one p:anim:\n{block}");
    let tag = anim_tag(block);
    assert!(tag.contains(&format!("to=\"{to}\"")), "to={to}: {tag}");
    assert!(tag.contains("calcmode=\"lin\""), "{tag}");
    assert!(tag.contains("valueType=\"num\""), "{tag}");
    assert!(block.contains("<p:attrName>style.fontSize</p:attrName>"), "animates style.fontSize:\n{block}");
    assert!(block.contains("override=\"childStyle\""), "{block}");
    let ctn_at = block[block.find("<p:anim ").expect("anim")..].find("<p:cTn ").expect("cTn");
    let ctn = &block[block.find("<p:anim ").expect("anim") + ctn_at..];
    let ctn = &ctn[..ctn.find('>').expect("end")];
    assert!(ctn.contains("fill=\"hold\""), "the text keeps its new size: {ctn}");
}

#[test]
fn increase_writes_font_size_150_percent() {
    let (b, a) = written("increase", 2000, None);
    assert_font_size(&b, "1.5");
    assert_eq!((a.option.as_str(), a.amount), ("increase", None));
}

#[test]
fn decrease_writes_font_size_50_percent() {
    let (b, a) = written("decrease", 2000, None);
    assert_font_size(&b, "0.5");
    assert_eq!((a.option.as_str(), a.amount), ("decrease", None));
}

#[test]
fn a_set_amount_is_written_and_read_back() {
    let (b, a) = written("increase", 1000, Some(2.0));
    assert_font_size(&b, "2");
    assert_eq!(a.amount, Some(2.0));

    let (b, a) = written("decrease", 1000, Some(0.25));
    assert_font_size(&b, "0.25");
    assert_eq!(a.amount, Some(0.25));
}

#[test]
fn a_bad_amount_falls_back_to_the_default() {
    let (b, a) = written("increase", 2000, Some(f64::NAN));
    assert_font_size(&b, "1.5");
    assert_eq!(a.amount, None);
    let (b, _) = written("increase", 2000, Some(-1.0));
    assert_font_size(&b, "1.5");
}
