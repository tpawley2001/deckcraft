//! Animations authored on a slide layout or the slide master (`p:timing`, ECMA-376 Part 1
//! §19.3.1.48 inside `p:sldLayout` / `p:sldMaster`) survive open and save, and are dropped rather
//! than left pointing at a shape that no longer exists.

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_model::{LayoutType, defaults};

fn deck() -> Vec<u8> {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let slide = defaults::new_slide(&mut p, layout).expect("slide");
    p.slides.push(Arc::new(slide));
    deckcraft_pptx::export(&p).expect("export")
}

fn entries(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    (0..zip.len())
        .map(|i| {
            let mut e = zip.by_index(i).expect("entry");
            let mut d = vec![];
            e.read_to_end(&mut d).expect("read");
            (e.name().to_string(), d)
        })
        .collect()
}

fn pack(list: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (n, d) in list {
        out.start_file(n, zip::write::SimpleFileOptions::default()).expect("start");
        out.write_all(d).expect("write");
    }
    out.finish().expect("finish").into_inner()
}

fn text(list: &[(String, Vec<u8>)], name: &str) -> String {
    list.iter().find(|(n, _)| n == name).map(|(_, d)| String::from_utf8_lossy(d).into_owned()).unwrap_or_default()
}

/// The (id, name) of every `p:cNvPr` in the part, in document order. The first is the shape tree's own.
fn shape_ids(xml: &str) -> Vec<(String, String)> {
    let attr = |tag: &str, a: &str| -> String {
        let k = format!(" {a}=\"");
        tag.find(&k).map(|i| tag[i + k.len()..].split('"').next().unwrap_or("").to_string()).unwrap_or_default()
    };
    xml.match_indices("<p:cNvPr ")
        .map(|(i, _)| {
            let tag = &xml[i..i + xml[i..].find('>').unwrap()];
            (attr(tag, "id"), attr(tag, "name"))
        })
        .collect()
}

/// A click-triggered Fade entrance (presetID 10) on shape `spid`, with its build list.
fn timing(spid: &str) -> String {
    format!(
        r#"<p:timing><p:tnLst><p:par><p:cTn id="1" dur="indefinite" restart="never" nodeType="tmRoot"><p:childTnLst><p:seq concurrent="1" nextAc="seek"><p:cTn id="2" dur="indefinite" nodeType="mainSeq"><p:childTnLst><p:par><p:cTn id="3" fill="hold"><p:stCondLst><p:cond delay="indefinite"/></p:stCondLst><p:childTnLst><p:par><p:cTn id="4" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:par><p:cTn id="5" presetID="10" presetClass="entr" presetSubtype="0" fill="hold" nodeType="clickEffect"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:set><p:cBhvr><p:cTn id="6" dur="1" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst></p:cTn><p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl><p:attrNameLst><p:attrName>style.visibility</p:attrName></p:attrNameLst></p:cBhvr><p:to><p:strVal val="visible"/></p:to></p:set><p:animEffect transition="in" filter="fade"><p:cBhvr><p:cTn id="7" dur="500"/><p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl></p:cBhvr></p:animEffect></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn><p:prevCondLst><p:cond evt="onPrev" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:prevCondLst><p:nextCondLst><p:cond evt="onNext" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:nextCondLst></p:seq></p:childTnLst></p:cTn></p:par></p:tnLst><p:bldLst><p:bldP spid="{spid}" grpId="0"/></p:bldLst></p:timing>"#
    )
}

/// Insert `t` where the schema puts `p:timing`: before `p:hf`, `p:txStyles` (master) or `p:extLst`
/// that follow the shape tree, else before the root's closing tag.
fn insert_timing(xml: &str, t: &str) -> String {
    let after = xml.find("</p:cSld>").expect("cSld");
    let rest = &xml[after..];
    let at = ["<p:hf", "<p:txStyles", "<p:extLst"]
        .iter()
        .filter_map(|tag| rest.find(tag))
        .min()
        .or_else(|| rest.rfind("</p:sld"))
        .expect("root close")
        + after;
    format!("{}{t}{}", &xml[..at], &xml[at..])
}

struct Fixture {
    bytes: Vec<u8>,
    layout_part: String,
    layout_spid: String,
    layout_shape_name: String,
    master_spid: String,
}

fn with_timelines() -> Fixture {
    let mut list = entries(&deck());
    let mut layout = None;
    let mut master_spid = String::new();
    for (n, d) in list.iter_mut() {
        let s = String::from_utf8_lossy(d).into_owned();
        if layout.is_none() && n.starts_with("ppt/slideLayouts/slideLayout") && n.ends_with(".xml") {
            let ids = shape_ids(&s);
            if let Some((id, name)) = ids.get(1).cloned() {
                *d = insert_timing(&s, &timing(&id)).into_bytes();
                layout = Some((n.clone(), id, name));
            }
        } else if n == "ppt/slideMasters/slideMaster1.xml" {
            let (id, _) = shape_ids(&s).get(1).cloned().expect("master has a shape");
            *d = insert_timing(&s, &timing(&id)).into_bytes();
            master_spid = id;
        }
    }
    let (layout_part, layout_spid, layout_shape_name) = layout.expect("a layout with a shape");
    assert!(!master_spid.is_empty());
    Fixture { bytes: pack(&list), layout_part, layout_spid, layout_shape_name, master_spid }
}

fn twice(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    let once = deckcraft_pptx::export(&deckcraft_pptx::import(bytes).expect("import")).expect("export");
    entries(&deckcraft_pptx::export(&deckcraft_pptx::import(&once).expect("reimport")).expect("export again"))
}

#[test]
fn layout_timing_survives_two_saves_in_schema_order() {
    let f = with_timelines();
    let list = twice(&f.bytes);
    // Find the layout that still holds the animated shape (part numbering may change on save).
    let layouts: Vec<String> = list
        .iter()
        .filter(|(n, _)| n.starts_with("ppt/slideLayouts/slideLayout") && n.ends_with(".xml"))
        .map(|(_, d)| String::from_utf8_lossy(d).into_owned())
        .filter(|s| s.contains("<p:timing"))
        .collect();
    assert_eq!(layouts.len(), 1, "exactly one layout should carry the timeline (was {})", f.layout_part);
    let xml = &layouts[0];
    assert_eq!(xml.matches("<p:timing").count(), 1, "{xml}");
    let spid = format!("spid=\"{}\"", f.layout_spid);
    let t = &xml[xml.find("<p:timing").unwrap()..xml.find("</p:timing>").unwrap()];
    assert!(t.contains("presetID=\"10\""), "{t}");
    assert!(t.contains(&spid), "timeline must still target the same shape id: {t}");
    assert!(t.contains("<p:bldP") , "build list kept: {t}");
    // The target id still names a shape on that layout.
    assert!(shape_ids(xml).iter().any(|(id, _)| *id == f.layout_spid), "spid {} missing from layout", f.layout_spid);
    // Schema order: after cSld/clrMapOvr/transition, before hf/extLst.
    let ti = xml.find("<p:timing").unwrap();
    assert!(ti > xml.find("</p:cSld>").unwrap());
    if let Some(c) = xml.find("<p:clrMapOvr") {
        assert!(ti > c);
    }
    if let Some(tr) = xml.find("<p:transition") {
        assert!(ti > tr);
    }
    for later in ["<p:hf", "<p:extLst"] {
        if let Some(i) = xml[xml.find("</p:cSld>").unwrap()..].find(later) {
            assert!(ti < i + xml.find("</p:cSld>").unwrap(), "timing must come before {later}");
        }
    }
}

#[test]
fn master_timing_survives_two_saves_before_text_styles() {
    let f = with_timelines();
    let list = twice(&f.bytes);
    let xml = text(&list, "ppt/slideMasters/slideMaster1.xml");
    assert_eq!(xml.matches("<p:timing").count(), 1, "{xml}");
    let ti = xml.find("<p:timing").unwrap();
    let t = &xml[ti..xml.find("</p:timing>").unwrap()];
    assert!(t.contains(&format!("spid=\"{}\"", f.master_spid)) && t.contains("presetID=\"10\""), "{t}");
    assert!(ti > xml.find("</p:cSld>").unwrap());
    if let Some(l) = xml.find("<p:sldLayoutIdLst") {
        assert!(ti > l);
    }
    assert!(ti < xml.find("<p:txStyles").expect("txStyles"), "timing must come before txStyles");
}

#[test]
fn slides_gain_no_timing() {
    let list = twice(&with_timelines().bytes);
    let slide = text(&list, "ppt/slides/slide1.xml");
    assert!(!slide.contains("presetID=\"10\""), "{slide}");
}

#[test]
fn deleting_the_animated_layout_shape_drops_the_layout_timeline() {
    let f = with_timelines();
    let mut p = deckcraft_pptx::import(&f.bytes).expect("import");
    let mut removed = 0;
    for m in p.masters.iter_mut() {
        let m = Arc::make_mut(m);
        for l in m.layouts.iter_mut() {
            let before = l.shapes.len();
            l.shapes.retain(|s| s.name != f.layout_shape_name);
            removed += before - l.shapes.len();
        }
    }
    assert!(removed >= 1, "fixture shape {:?} not found in any layout", f.layout_shape_name);
    let list = entries(&deckcraft_pptx::export(&p).expect("export"));
    for (n, d) in &list {
        if n.starts_with("ppt/slideLayouts/slideLayout") && n.ends_with(".xml") {
            let s = String::from_utf8_lossy(d);
            assert!(!s.contains("<p:timing"), "{n} still has a timeline after its target was deleted: {s}");
        }
    }
    // The master's own timeline is untouched.
    assert!(text(&list, "ppt/slideMasters/slideMaster1.xml").contains("<p:timing"));
}
