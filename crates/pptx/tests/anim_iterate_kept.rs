//! Effect Options > Animate text "By word" / "By letter" (`p:iterate`, ECMA-376 §19.5.49) survives
//! import and export, on whole-shape effects and on each effect of a by-paragraph build.

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_geom::Xfrm;
use deckcraft_model::{LayoutType, Shape, ShapeId, TextBody, defaults};

fn deck() -> Vec<u8> {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let mut slide = defaults::new_slide(&mut p, layout).expect("slide");
    let shape = Shape {
        id: ShapeId(p.alloc_id().expect("id")),
        name: "Box".into(),
        xfrm: Some(Xfrm::new(100.0, 100.0, 300.0, 150.0)),
        text: Some(TextBody::from_text("Hello world\nSecond line")),
        ..Default::default()
    };
    slide.shapes.push(shape);
    p.slides.push(Arc::new(slide));
    deckcraft_pptx::export(&p).expect("export")
}

/// One Fly In effect node (`presetID` 2, from bottom) on `spid`, optionally on one paragraph.
fn effect(id: u32, spid: &str, para: Option<u32>, node: &str, iterate: &str) -> String {
    let tgt = match para {
        Some(n) => format!(r#"<p:spTgt spid="{spid}"><p:txEl><p:pRg st="{n}" end="{n}"/></p:txEl></p:spTgt>"#),
        None => format!(r#"<p:spTgt spid="{spid}"/>"#),
    };
    let anim = |cid: u32, attr: &str, from: &str| {
        format!(
            r##"<p:anim calcmode="lin" valueType="num"><p:cBhvr additive="base"><p:cTn id="{cid}" dur="500" fill="hold"/><p:tgtEl>{tgt}</p:tgtEl><p:attrNameLst><p:attrName>{attr}</p:attrName></p:attrNameLst></p:cBhvr><p:tavLst><p:tav tm="0"><p:val><p:strVal val="{from}"/></p:val></p:tav><p:tav tm="100000"><p:val><p:strVal val="#{attr}"/></p:val></p:tav></p:tavLst></p:anim>"##
        )
    };
    format!(
        r#"<p:par><p:cTn id="{id}" presetID="2" presetClass="entr" presetSubtype="4" fill="hold" grpId="0" nodeType="{node}"><p:stCondLst><p:cond delay="0"/></p:stCondLst>{iterate}<p:childTnLst><p:set><p:cBhvr><p:cTn id="{}" dur="1" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst></p:cTn><p:tgtEl>{tgt}</p:tgtEl><p:attrNameLst><p:attrName>style.visibility</p:attrName></p:attrNameLst></p:cBhvr><p:to><p:strVal val="visible"/></p:to></p:set>{}{}</p:childTnLst></p:cTn></p:par>"#,
        id + 1,
        anim(id + 2, "ppt_x", "#ppt_x"),
        anim(id + 3, "ppt_y", "1+#ppt_h/2"),
    )
}

/// A click sequence holding `effects` (already wrapped as `p:par`), plus the build list.
fn timing(effects: &str, bld: &str) -> String {
    format!(
        r#"<p:timing><p:tnLst><p:par><p:cTn id="1" dur="indefinite" restart="never" nodeType="tmRoot"><p:childTnLst><p:seq concurrent="1" nextAc="seek"><p:cTn id="2" dur="indefinite" nodeType="mainSeq"><p:childTnLst><p:par><p:cTn id="3" fill="hold"><p:stCondLst><p:cond delay="indefinite"/></p:stCondLst><p:childTnLst><p:par><p:cTn id="4" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst>{effects}</p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn><p:prevCondLst><p:cond evt="onPrev" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:prevCondLst><p:nextCondLst><p:cond evt="onNext" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:nextCondLst></p:seq></p:childTnLst></p:cTn></p:par></p:tnLst>{bld}</p:timing>"#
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

/// The deck with a timing built by `make(spid)` inserted where ECMA-376 §19.3.1.38 puts it.
fn with_timing(make: impl Fn(&str) -> String) -> Vec<u8> {
    rewrite_slide(&deck(), |xml| {
        let at = xml.find("name=\"Box\"").expect("Box");
        let id_at = xml[..at].rfind("id=\"").expect("cNvPr id") + 4;
        let spid = &xml[id_at..id_at + xml[id_at..].find('"').unwrap()];
        let t = make(spid);
        match xml.find("<p:extLst>") {
            Some(i) if i > xml.find("</p:cSld>").unwrap_or(0) => format!("{}{t}{}", &xml[..i], &xml[i..]),
            _ => xml.replacen("</p:sld>", &format!("{t}</p:sld>"), 1),
        }
    })
}

fn round_trip(bytes: &[u8]) -> (deckcraft_model::Presentation, String) {
    let p = deckcraft_pptx::import(bytes).expect("import");
    let xml = slide_xml(&deckcraft_pptx::export(&p).expect("export"));
    (p, xml)
}

/// Every `p:iterate` sits after the effect node's `</p:stCondLst>` and right before its `<p:childTnLst>`.
fn assert_schema_position(xml: &str) {
    for (i, _) in xml.match_indices("<p:iterate") {
        assert!(xml[..i].ends_with("</p:stCondLst>"), "p:iterate not right after stCondLst: {xml}");
        let close = i + xml[i..].find("</p:iterate>").expect("closed") + "</p:iterate>".len();
        assert!(xml[close..].starts_with("<p:childTnLst>"), "p:iterate not right before childTnLst: {xml}");
    }
}

#[test]
fn by_letter_percent_delay_is_kept() {
    let it = r#"<p:iterate type="lt"><p:tmPct val="10000"/></p:iterate>"#;
    let bld = |spid: &str| format!(r#"<p:bldLst><p:bldP spid="{spid}" grpId="0"/></p:bldLst>"#);
    let (p, xml) = round_trip(&with_timing(|spid| timing(&effect(5, spid, None, "clickEffect", it), &bld(spid))));
    let a = &p.slides[0].animations;
    assert_eq!(a.len(), 1, "{a:?}");
    let v = serde_json::to_value(&a[0]).expect("json");
    assert!(v.get("iterate").is_some_and(|i| !i.is_null()), "iterate not read: {v}");
    assert_eq!(xml.matches(it).count(), 1, "{xml}");
    assert_schema_position(&xml);
}

#[test]
fn by_word_backwards_absolute_delay_is_kept() {
    let it = r#"<p:iterate type="wd" backwards="1"><p:tmAbs val="250"/></p:iterate>"#;
    let bld = |spid: &str| format!(r#"<p:bldLst><p:bldP spid="{spid}" grpId="0"/></p:bldLst>"#);
    let (_, xml) = round_trip(&with_timing(|spid| timing(&effect(5, spid, None, "clickEffect", it), &bld(spid))));
    assert_eq!(xml.matches(it).count(), 1, "{xml}");
    assert_schema_position(&xml);
}

#[test]
fn every_paragraph_effect_of_a_by_paragraph_build_keeps_its_iterate() {
    let it = r#"<p:iterate type="lt"><p:tmPct val="100000"/></p:iterate>"#;
    let bld = |spid: &str| format!(r#"<p:bldLst><p:bldP spid="{spid}" grpId="0" build="p"/></p:bldLst>"#);
    let bytes = with_timing(|spid| {
        let effects = format!("{}{}", effect(5, spid, Some(0), "clickEffect", it), effect(9, spid, Some(1), "afterEffect", it));
        timing(&effects, &bld(spid))
    });
    let (_, xml) = round_trip(&bytes);
    assert_eq!(xml.matches(it).count(), 2, "{xml}");
    assert_schema_position(&xml);
    // A second save keeps them too.
    let twice = slide_xml(
        &deckcraft_pptx::export(&deckcraft_pptx::import(&deckcraft_pptx::export(&deckcraft_pptx::import(&bytes).unwrap()).unwrap()).unwrap())
            .unwrap(),
    );
    assert_eq!(twice.matches(it).count(), 2, "{twice}");
}

#[test]
fn effects_without_iterate_write_none() {
    let bld = |spid: &str| format!(r#"<p:bldLst><p:bldP spid="{spid}" grpId="0"/></p:bldLst>"#);
    let (p, xml) = round_trip(&with_timing(|spid| timing(&effect(5, spid, None, "clickEffect", ""), &bld(spid))));
    let v = serde_json::to_value(&p.slides[0].animations[0]).expect("json");
    assert!(v.get("iterate").is_none_or(|i| i.is_null()), "{v}");
    assert!(!xml.contains("<p:iterate"), "{xml}");
}
