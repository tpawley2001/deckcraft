//! Behaviours kept from the file for presets DeckCraft doesn't model are written back only while
//! the animation is unedited; ids stay unique and natively modelled effects write as before.

use std::collections::HashSet;
use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_geom::Xfrm;
use deckcraft_model::anim::{AnimClass, AnimStart, Animation};
use deckcraft_model::{Presentation, Shape, ShapeId, defaults};

fn deck(effects: &[(&str, AnimClass)]) -> Presentation {
    let mut p = defaults::new_presentation(None);
    let mut shapes = vec![];
    let mut anims = vec![];
    for (i, (effect, class)) in effects.iter().enumerate() {
        let id = ShapeId(p.alloc_id().expect("id"));
        let y = 20.0 + 110.0 * i as f64;
        shapes.push(Shape { id, name: format!("Box {i}"), xfrm: Some(Xfrm::new(20.0, y, 200.0, 100.0)), ..Default::default() });
        anims.push(Animation { shape: id, class: *class, effect: (*effect).into(), duration_ms: 500, ..Default::default() });
    }
    let sl = Arc::make_mut(&mut p.slides[0]);
    sl.shapes = shapes;
    sl.animations = anims;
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

/// Every written Fade becomes PowerPoint's entrance preset 35 (Pinwheel) carrying two `p:anim`
/// behaviours on `ppt_w`/`ppt_h`, which DeckCraft has no native model for.
fn as_preset_35(xml: &str) -> String {
    let mut out = String::new();
    let mut rest = xml;
    let mut next_id = 900;
    while let Some(at) = rest.find("<p:animEffect transition=\"in\" filter=\"fade\">") {
        let end = at + rest[at..].find("</p:animEffect>").expect("end") + "</p:animEffect>".len();
        let s = &rest[at..end];
        let sp = s.find("spid=\"").expect("spid") + 6;
        let spid = &s[sp..sp + s[sp..].find('"').expect("quote")];
        out.push_str(&rest[..at]);
        for (attr, from, to) in [("ppt_w", "2/3*#ppt_w", "#ppt_w"), ("ppt_h", "2/3*#ppt_h", "#ppt_h")] {
            out.push_str(&format!(
                r#"<p:anim calcmode="lin" valueType="num"><p:cBhvr><p:cTn id="{next_id}" dur="500" fill="hold"/><p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl><p:attrNameLst><p:attrName>{attr}</p:attrName></p:attrNameLst></p:cBhvr><p:tavLst><p:tav tm="0"><p:val><p:strVal val="{from}"/></p:val></p:tav><p:tav tm="100000"><p:val><p:strVal val="{to}"/></p:val></p:tav></p:tavLst></p:anim>"#
            ));
            next_id += 1;
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    out.replace(r#"presetID="10" presetClass="entr" presetSubtype="0""#, r#"presetID="35" presetClass="entr" presetSubtype="0""#)
}

fn imported_kept_deck(n: usize) -> Presentation {
    let p = deck(&vec![("fade", AnimClass::Entrance); n]);
    let bytes = rewrite_slide(&deckcraft_pptx::export(&p).expect("export"), as_preset_35);
    deckcraft_pptx::import(&bytes).expect("import")
}

fn ctn_ids(xml: &str) -> Vec<u32> {
    xml.split("<p:cTn id=\"").skip(1).filter_map(|s| s.split('"').next()?.parse().ok()).collect()
}

#[test]
fn changing_the_effect_regenerates_its_behaviours() {
    let mut p = imported_kept_deck(1);
    let a = &mut Arc::make_mut(&mut p.slides[0]).animations[0];
    assert!(a.kept.is_some());
    a.effect = "fly".into();
    a.option = "b".into();
    let xml = slide_xml(&deckcraft_pptx::export(&p).expect("export"));
    assert!(!xml.contains("2/3*#ppt_w"), "kept behaviours written for an edited effect: {xml}");
    assert!(xml.contains("<p:attrName>ppt_x</p:attrName>") && xml.contains("1+#ppt_h/2"), "{xml}");
    assert!(xml.contains(r#"presetID="2""#), "{xml}");
}

#[test]
fn changing_the_duration_regenerates_its_behaviours() {
    let mut p = imported_kept_deck(1);
    Arc::make_mut(&mut p.slides[0]).animations[0].duration_ms = 2000;
    let xml = slide_xml(&deckcraft_pptx::export(&p).expect("export"));
    assert!(!xml.contains("2/3*#ppt_w") && xml.contains(r#"dur="2000""#), "{xml}");
}

#[test]
fn start_and_delay_edits_keep_the_behaviours() {
    let mut p = imported_kept_deck(1);
    let a = &mut Arc::make_mut(&mut p.slides[0]).animations[0];
    a.start = AnimStart::AfterPrevious;
    a.delay_ms = 250;
    let xml = slide_xml(&deckcraft_pptx::export(&p).expect("export"));
    assert!(xml.contains("2/3*#ppt_w") && xml.contains(r#"presetID="35""#), "{xml}");
}

#[test]
fn time_node_ids_stay_unique() {
    let mut p = imported_kept_deck(3);
    let sl = Arc::make_mut(&mut p.slides[0]);
    let first = sl.shapes[0].id;
    sl.animations.insert(1, Animation { shape: first, class: AnimClass::Emphasis, effect: "spin".into(), ..Default::default() });
    let xml = slide_xml(&deckcraft_pptx::export(&p).expect("export"));
    assert_eq!(xml.matches("2/3*#ppt_w").count(), 3, "{xml}");
    let ids = ctn_ids(&xml);
    assert_eq!(ids.iter().collect::<HashSet<_>>().len(), ids.len(), "duplicate cTn ids: {ids:?}");
    // The kept targets point at the shapes' written ids.
    let reread = deckcraft_pptx::import(&deckcraft_pptx::export(&p).expect("export")).expect("import");
    let targets: Vec<ShapeId> = reread.slides[0].animations.iter().map(|a| a.shape).collect();
    let shapes: Vec<ShapeId> = reread.slides[0].shapes.iter().map(|s| s.id).collect();
    assert_eq!(targets, [shapes[0], shapes[0], shapes[1], shapes[2]]);
}

#[test]
fn natively_modelled_effects_write_the_same_xml() {
    let p = deck(&[("fade", AnimClass::Entrance), ("fly", AnimClass::Entrance), ("spin", AnimClass::Emphasis), ("zoomOut", AnimClass::Exit)]);
    let once = deckcraft_pptx::export(&p).expect("export");
    let mut q = deckcraft_pptx::import(&once).expect("import");
    let kept = slide_xml(&deckcraft_pptx::export(&q).expect("export"));
    for a in &mut Arc::make_mut(&mut q.slides[0]).animations {
        a.kept = None;
    }
    let regenerated = slide_xml(&deckcraft_pptx::export(&q).expect("export"));
    assert_eq!(kept, regenerated);
    assert_eq!(slide_xml(&once), regenerated);
}
