//! Synthetic paragraph build retention through edits, id remapping and native saves.
use deckcraft_model::{LayoutType, defaults};
use quick_xml::{NsReader, events::Event, name::ResolveResult};
use std::collections::BTreeMap;
use std::io::{Cursor, Read, Write};
use std::sync::Arc;
const P: &str = "http://schemas.openxmlformats.org/presentationml/2006/main";
const A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const SLIDE: &str = "ppt/slides/slide1.xml";
#[derive(Debug)]
struct Element {
    path: Vec<(String, String)>,
    attrs: BTreeMap<String, String>,
}
fn parse(xml: &str) -> Vec<Element> {
    let mut reader = NsReader::from_str(xml);
    let mut path = Vec::new();
    let mut out = Vec::new();
    loop {
        let (ns, event) = reader.read_resolved_event().expect("well-formed XML");
        let is_start = matches!(&event, Event::Start(_));
        match event {
            Event::Start(e) | Event::Empty(e) => {
                let uri = match ns {
                    ResolveResult::Bound(n) => String::from_utf8(n.as_ref().to_vec()).expect("namespace"),
                    ResolveResult::Unbound => String::new(),
                    ResolveResult::Unknown(_) => panic!("unbound prefix"),
                };
                let name = String::from_utf8(e.local_name().as_ref().to_vec()).expect("name");
                let attrs = e
                    .attributes()
                    .map(|a| {
                        let a = a.expect("attribute");
                        (
                            String::from_utf8(a.key.as_ref().to_vec()).expect("key"),
                            a.normalized_value(quick_xml::XmlVersion::default()).expect("value").into_owned(),
                        )
                    })
                    .collect();
                let mut here = path.clone();
                here.push((uri, name));
                if is_start {
                    path = here.clone();
                }
                out.push(Element { path: here, attrs });
            }
            Event::End(_) => {
                path.pop().expect("balanced XML");
            }
            Event::Eof => break,
            _ => {}
        }
    }
    assert!(path.is_empty());
    out
}
fn selected<'a>(els: &'a [Element], suffix: &[(&str, &str)]) -> Vec<&'a Element> {
    els.iter()
        .filter(|e| {
            e.path.len() >= suffix.len() && e.path[e.path.len() - suffix.len()..].iter().zip(suffix).all(|((ns, n), (s, t))| ns == s && n == t)
        })
        .collect()
}
fn base() -> Vec<u8> {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let s = defaults::new_slide(&mut p, layout).expect("slide");
    p.slides.push(Arc::new(s));
    deckcraft_pptx::export(&p).expect("export")
}
fn part(bytes: &[u8], name: &str) -> String {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut s = String::new();
    z.by_name(name).expect("part").read_to_string(&mut s).expect("UTF-8");
    s
}
fn patch(bytes: &[u8], name: &str, f: impl Fn(&str) -> String) -> Vec<u8> {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..z.len() {
        let mut e = z.by_index(i).expect("entry");
        let n = e.name().to_owned();
        let mut b = Vec::new();
        e.read_to_end(&mut b).expect("read");
        if n == name {
            b = f(std::str::from_utf8(&b).expect("xml")).into_bytes();
        }
        out.start_file(n, zip::write::SimpleFileOptions::default()).expect("start");
        out.write_all(&b).expect("write");
    }
    out.finish().expect("finish").into_inner()
}

fn fixture(options: &str) -> Vec<u8> {
    let shapes: String = ["first", "second"].iter().zip([42, 99]).map(|(name, id)| format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="{name}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr/><p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:t>one</a:t></a:r></a:p><a:p><a:r><a:t>two</a:t></a:r></a:p></p:txBody></p:sp>"#
    )).collect();
    // Reverse order, interrupted by another shape, and a second group on the first shape.
    let effects: String = [(42, 7, 1), (99, 7, 0), (42, 7, 0), (42, 8, 1)].iter().enumerate().map(|(i, (spid, grp, para))| {
        let id = 10 + i * 2;
        format!(r#"<p:par><p:cTn id="{id}" presetID="1" presetClass="entr" grpId="{grp}" nodeType="clickEffect"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:set><p:cBhvr><p:cTn id="{}" dur="1"/><p:tgtEl><p:spTgt spid="{spid}"><p:txEl><p:pRg st="{para}" end="{para}"/></p:txEl></p:spTgt></p:tgtEl></p:cBhvr><p:to><p:strVal val="visible"/></p:to></p:set></p:childTnLst></p:cTn></p:par>"#, id+1)
    }).collect();
    let xml = format!(
        r#"<p:sld xmlns:p="{P}" xmlns:a="{A}"><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{shapes}</p:spTree></p:cSld><p:timing><p:tnLst><p:par><p:cTn id="1" nodeType="tmRoot" dur="indefinite"><p:childTnLst>{effects}</p:childTnLst></p:cTn></p:par></p:tnLst><p:bldLst><p:bldP spid="42" grpId="7" build="p" {options}/><p:bldP spid="99" grpId="7" build="allAtOnce" animBg="0" rev="0" uiExpand="0" autoUpdateAnimBg="1"/><p:bldP spid="42" grpId="8" build="whole"/></p:bldLst></p:timing></p:sld>"#
    );
    patch(&base(), SLIDE, |_| xml.clone())
}

fn save_native(p: &deckcraft_model::Presentation) -> Vec<u8> {
    let p = serde_json::from_slice(&serde_json::to_vec(p).expect("native encode")).expect("native decode");
    deckcraft_pptx::export(&p).expect("export")
}

fn build<'a>(els: &'a [Element], name: &str, group: &str) -> &'a Element {
    let shape =
        selected(els, &[(P, "nvSpPr"), (P, "cNvPr")]).into_iter().find(|e| e.attrs.get("name").is_some_and(|n| n == name)).expect("named shape");
    let id = shape.attrs.get("id").expect("shape id");
    let builds: Vec<_> = selected(els, &[(P, "bldLst"), (P, "bldP")])
        .into_iter()
        .filter(|e| e.attrs.get("spid") == Some(id) && e.attrs.get("grpId").is_some_and(|g| g == group))
        .collect();
    assert_eq!(builds.len(), 1, "one build per shape and group");
    builds[0]
}

#[test]
fn absent_options_stay_absent_and_shapes_and_groups_stay_isolated_after_edit() {
    let mut p = deckcraft_pptx::import(&fixture("")).expect("import");
    let slide = Arc::make_mut(&mut p.slides[0]);
    assert_eq!(slide.animations.len(), 4, "reverse/interrupted effects stay separate");
    assert_eq!(slide.animations.iter().map(|a| a.paragraph).collect::<Vec<_>>(), [Some(1), Some(0), Some(0), Some(1)]);
    slide.animations[0].duration_ms = 750; // Force behaviour rebuilding as well as timing emission.
    slide.shapes.swap(0, 1); // File shape ids change on export.
    let mut bytes = save_native(&p);
    for _ in 0..2 {
        let xml = part(&bytes, SLIDE);
        let els = parse(&xml);
        assert_eq!(selected(&els, &[(P, "bldLst"), (P, "bldP")]).len(), 4);
        let first = build(&els, "first", "0");
        assert_eq!(first.attrs.get("build").map(String::as_str), Some("p"));
        for key in ["bldLvl", "rev", "uiExpand", "autoUpdateAnimBg", "animBg"] {
            assert!(!first.attrs.contains_key(key), "absent {key}");
        }
        let resumed = build(&els, "first", "1");
        assert_eq!(resumed.attrs.get("build").map(String::as_str), Some("p"));
        for key in ["bldLvl", "rev", "uiExpand", "autoUpdateAnimBg", "animBg"] {
            assert!(!resumed.attrs.contains_key(key), "absent {key} on resumed build");
        }
        let second = build(&els, "second", "0");
        for (key, value) in [("build", "allAtOnce"), ("rev", "0"), ("uiExpand", "0"), ("autoUpdateAnimBg", "1"), ("animBg", "0")] {
            assert_eq!(second.attrs.get(key).map(String::as_str), Some(value));
        }
        assert_eq!(build(&els, "first", "2").attrs.get("build").map(String::as_str), Some("whole"));
        let effects = selected(&els, &[(P, "par"), (P, "cTn")]).into_iter().filter(|e| e.attrs.contains_key("presetID")).collect::<Vec<_>>();
        assert_eq!(
            effects.iter().map(|e| e.attrs.get("grpId").map(String::as_str)).collect::<Vec<_>>(),
            [Some("0"), Some("0"), Some("1"), Some("2")]
        );
        let ranges = selected(&els, &[(P, "txEl"), (P, "pRg")]);
        assert_eq!(ranges.iter().map(|e| e.attrs.get("st").map(String::as_str)).collect::<Vec<_>>(), [Some("1"), Some("0"), Some("0"), Some("1")]);
        bytes = save_native(&deckcraft_pptx::import(&bytes).expect("reimport"));
    }
}

#[test]
fn full_unsigned_build_level_and_explicit_options_survive_effect_edit() {
    let mut p =
        deckcraft_pptx::import(&fixture(r#"bldLvl="4294967295" rev="true" uiExpand="false" autoUpdateAnimBg="0" animBg="1""#)).expect("import");
    Arc::make_mut(&mut p.slides[0]).animations[0].effect = "fade".into();
    Arc::make_mut(&mut p.slides[0]).animations[0].duration_ms = 900;
    let els = parse(&part(&save_native(&p), SLIDE));
    // Both uninterrupted runs retain the authored options, on their respective new groups.
    for group in ["0", "1"] {
        let b = build(&els, "first", group);
        for (key, value) in [("bldLvl", "4294967295"), ("rev", "1"), ("uiExpand", "0"), ("autoUpdateAnimBg", "0"), ("animBg", "1")] {
            assert_eq!(b.attrs.get(key).map(String::as_str), Some(value));
        }
    }
}

#[test]
fn opaque_layout_timing_keeps_build_options_through_native_saves() {
    let layout_part = "ppt/slideLayouts/slideLayout1.xml";
    let xml = part(&fixture(r#"bldLvl="2" rev="1" uiExpand="1" autoUpdateAnimBg="0""#), SLIDE)
        .replacen("<p:sld ", "<p:sldLayout ", 1)
        .replace("</p:sld>", "</p:sldLayout>");
    let mut bytes = patch(&base(), layout_part, |_| xml.clone());
    for _ in 0..2 {
        bytes = save_native(&deckcraft_pptx::import(&bytes).expect("import layout"));
        let els = parse(&part(&bytes, layout_part));
        let b = build(&els, "first", "7");
        for (key, value) in [("build", "p"), ("bldLvl", "2"), ("rev", "1"), ("uiExpand", "1"), ("autoUpdateAnimBg", "0")] {
            assert_eq!(b.attrs.get(key).map(String::as_str), Some(value));
        }
        assert_eq!(selected(&els, &[(P, "bldLst"), (P, "bldP")]).len(), 3);
    }
}

#[test]
fn collapsed_paragraph_build_keeps_options_when_expanded_on_save() {
    let mut p = deckcraft_pptx::import(&fixture(r#"bldLvl="2" rev="0" uiExpand="1" autoUpdateAnimBg="0""#)).expect("import");
    let slide = Arc::make_mut(&mut p.slides[0]);
    let first = slide.animations[0].shape;
    slide.animations.retain(|a| a.shape == first && a.paragraph_build.as_ref().is_some_and(|b| b.group == "7"));
    slide.animations.reverse(); // A normal, ascending two-paragraph build can be collapsed.
    let mut back = deckcraft_pptx::import(&save_native(&p)).expect("reimport");
    assert_eq!(back.slides[0].animations.len(), 1);
    assert_eq!(back.slides[0].animations[0].text_build, deckcraft_model::anim::TextBuild::ByParagraph);
    Arc::make_mut(&mut back.slides[0]).animations[0].duration_ms = 800;
    let els = parse(&part(&save_native(&back), SLIDE));
    assert_eq!(selected(&els, &[(P, "bldLst"), (P, "bldP")]).len(), 1);
    let b = build(&els, "first", "0");
    for (key, value) in [("build", "p"), ("bldLvl", "2"), ("rev", "0"), ("uiExpand", "1"), ("autoUpdateAnimBg", "0")] {
        assert_eq!(b.attrs.get(key).map(String::as_str), Some(value));
    }
}

#[test]
fn consecutive_paragraph_effects_share_one_build_and_keep_the_options() {
    let mut p = deckcraft_pptx::import(&fixture(r#"bldLvl="2" rev="1" uiExpand="0" autoUpdateAnimBg="1""#)).expect("import");
    // Put the two reverse-order effects next to each other, keeping them as individual effects.
    Arc::make_mut(&mut p.slides[0]).animations.swap(1, 2);
    // A different authored group on the same shape must still get its own build.
    Arc::make_mut(&mut p.slides[0]).animations.swap(2, 3);
    let bytes = save_native(&p);
    let els = parse(&part(&bytes, SLIDE));
    assert_eq!(selected(&els, &[(P, "bldLst"), (P, "bldP")]).len(), 3);
    let b = build(&els, "first", "0");
    for (key, value) in [("build", "p"), ("bldLvl", "2"), ("rev", "1"), ("uiExpand", "0"), ("autoUpdateAnimBg", "1")] {
        assert_eq!(b.attrs.get(key).map(String::as_str), Some(value));
    }
    assert_eq!(build(&els, "first", "1").attrs.get("build").map(String::as_str), Some("whole"));
    let back = deckcraft_pptx::import(&bytes).expect("reimport");
    assert_eq!(back.slides[0].animations.len(), 4);
    assert_eq!(back.slides[0].animations.iter().map(|a| a.paragraph).collect::<Vec<_>>(), [Some(1), Some(0), Some(1), Some(0)]);
}
