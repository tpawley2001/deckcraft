//! An entrance effect whose preset DeckCraft doesn't model natively (preset 23, subtype 272: two
//! `p:anim` behaviours on `ppt_w`/`ppt_h`) is written back with PowerPoint's own behaviours, not
//! regenerated as a Fade.

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_geom::Xfrm;
use deckcraft_model::{LayoutType, Shape, ShapeId, defaults};

fn deck() -> Vec<u8> {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let mut slide = defaults::new_slide(&mut p, layout).expect("slide");
    let shape =
        Shape { id: ShapeId(p.alloc_id().expect("id")), name: "Box".into(), xfrm: Some(Xfrm::new(100.0, 100.0, 200.0, 100.0)), ..Default::default() };
    slide.shapes.push(shape);
    p.slides.push(Arc::new(slide));
    deckcraft_pptx::export(&p).expect("export")
}

fn timing(spid: &str) -> String {
    let bhvr = |id: u32, attr: &str, from: &str, to: &str| {
        format!(
            r#"<p:anim calcmode="lin" valueType="num"><p:cBhvr><p:cTn id="{id}" dur="500" fill="hold"/><p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl><p:attrNameLst><p:attrName>{attr}</p:attrName></p:attrNameLst></p:cBhvr><p:tavLst><p:tav tm="0"><p:val><p:strVal val="{from}"/></p:val></p:tav><p:tav tm="100000"><p:val><p:strVal val="{to}"/></p:val></p:tav></p:tavLst></p:anim>"#
        )
    };
    format!(
        r#"<p:timing><p:tnLst><p:par><p:cTn id="1" dur="indefinite" restart="never" nodeType="tmRoot"><p:childTnLst><p:seq concurrent="1" nextAc="seek"><p:cTn id="2" dur="indefinite" nodeType="mainSeq"><p:childTnLst><p:par><p:cTn id="3" fill="hold"><p:stCondLst><p:cond delay="indefinite"/></p:stCondLst><p:childTnLst><p:par><p:cTn id="4" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:par><p:cTn id="5" presetID="23" presetClass="entr" presetSubtype="272" fill="hold" nodeType="clickEffect"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:set><p:cBhvr><p:cTn id="6" dur="1" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst></p:cTn><p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl><p:attrNameLst><p:attrName>style.visibility</p:attrName></p:attrNameLst></p:cBhvr><p:to><p:strVal val="visible"/></p:to></p:set>{}{}</p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn><p:prevCondLst><p:cond evt="onPrev" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:prevCondLst><p:nextCondLst><p:cond evt="onNext" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:nextCondLst></p:seq></p:childTnLst></p:cTn></p:par></p:tnLst></p:timing>"#,
        bhvr(7, "ppt_w", "2/3*#ppt_w", "#ppt_w"),
        bhvr(8, "ppt_h", "2/3*#ppt_h", "#ppt_h")
    )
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

fn with_zoom_effect() -> Vec<u8> {
    rewrite_slide(&deck(), |xml| {
        let at = xml.find("name=\"Box\"").expect("Box");
        let id_at = xml[..at].rfind("id=\"").expect("cNvPr id") + 4;
        let spid = &xml[id_at..id_at + xml[id_at..].find('"').unwrap()];
        let t = timing(spid);
        // p:timing follows p:clrMapOvr / p:transition and precedes p:extLst (ECMA-376 §19.3.1.38).
        match xml.find("<p:extLst>") {
            Some(i) if i > xml.find("</p:cSld>").unwrap_or(0) => format!("{}{t}{}", &xml[..i], &xml[i..]),
            _ => xml.replacen("</p:sld>", &format!("{t}</p:sld>"), 1),
        }
    })
}

#[test]
fn unmodelled_preset_keeps_its_behaviours() {
    let p = deckcraft_pptx::import(&with_zoom_effect()).expect("import");
    let out = deckcraft_pptx::export(&p).expect("export");
    let xml = slide_xml(&out);
    assert!(xml.contains("presetID=\"23\"") && xml.contains("presetSubtype=\"272\""), "{xml}");
    assert!(xml.contains("2/3*#ppt_w") && xml.contains("2/3*#ppt_h"), "behaviours regenerated: {xml}");
    assert!(!xml.contains("filter=\"fade\""), "written as a Fade: {xml}");
}

#[test]
fn kept_behaviours_survive_a_second_round_trip() {
    let p = deckcraft_pptx::import(&with_zoom_effect()).expect("import");
    let once = deckcraft_pptx::export(&p).expect("export");
    let twice = deckcraft_pptx::export(&deckcraft_pptx::import(&once).expect("reimport")).expect("export");
    assert_eq!(slide_xml(&once).matches("<p:anim ").count(), slide_xml(&twice).matches("<p:anim ").count());
    assert_eq!(slide_xml(&twice).matches("<p:anim ").count(), 2);
}
