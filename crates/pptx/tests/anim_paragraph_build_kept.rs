//! A by-paragraph build (`p:bldP build="p"`) of an effect DeckCraft doesn't model natively keeps each
//! paragraph's own behaviours on save (ECMA-376 Part 1 §19.5: `p:anim` tracks targeting
//! `p:spTgt/p:txEl/p:pRg`), instead of being regenerated as a Fade per paragraph.

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_geom::Xfrm;
use deckcraft_model::{LayoutType, Shape, ShapeId, TextBody, defaults};

fn deck() -> Vec<u8> {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let mut slide = defaults::new_slide(&mut p, layout).expect("slide");
    slide.shapes.push(Shape {
        id: ShapeId(p.alloc_id().expect("id")),
        name: "Box".into(),
        xfrm: Some(Xfrm::new(100.0, 100.0, 300.0, 200.0)),
        text: Some(TextBody::from_text("First\nSecond\nThird")),
        ..Default::default()
    });
    p.slides.push(Arc::new(slide));
    deckcraft_pptx::export(&p).expect("export")
}

/// One click group (outer `p:par`, ids `id`..`id+5`) playing `preset` on paragraph `para` of `spid`.
/// Zoom-like preset 23/272 carries two `p:anim` tracks; Fade (10) carries an `animEffect`.
fn click(id: u32, spid: &str, para: u32, preset: u32) -> String {
    let tgt = format!(r#"<p:spTgt spid="{spid}"><p:txEl><p:pRg st="{para}" end="{para}"/></p:txEl></p:spTgt>"#);
    let anim = |cid: u32, attr: &str, from: &str| {
        format!(
            r##"<p:anim calcmode="lin" valueType="num"><p:cBhvr><p:cTn id="{cid}" dur="500" fill="hold"/><p:tgtEl>{tgt}</p:tgtEl><p:attrNameLst><p:attrName>{attr}</p:attrName></p:attrNameLst></p:cBhvr><p:tavLst><p:tav tm="0"><p:val><p:strVal val="{from}"/></p:val></p:tav><p:tav tm="100000"><p:val><p:strVal val="#{attr}"/></p:val></p:tav></p:tavLst></p:anim>"##
        )
    };
    let (sub, tracks) = if preset == 23 {
        (272, format!("{}{}", anim(id + 4, "ppt_w", "2/3*#ppt_w"), anim(id + 5, "ppt_h", "2/3*#ppt_h")))
    } else {
        (
            0,
            format!(
                r#"<p:animEffect transition="in" filter="fade"><p:cBhvr><p:cTn id="{}" dur="500"/><p:tgtEl>{tgt}</p:tgtEl></p:cBhvr></p:animEffect>"#,
                id + 4
            ),
        )
    };
    format!(
        r#"<p:par><p:cTn id="{id}" fill="hold"><p:stCondLst><p:cond delay="indefinite"/></p:stCondLst><p:childTnLst><p:par><p:cTn id="{}" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:par><p:cTn id="{}" presetID="{preset}" presetClass="entr" presetSubtype="{sub}" fill="hold" grpId="0" nodeType="clickEffect"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:set><p:cBhvr><p:cTn id="{}" dur="1" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst></p:cTn><p:tgtEl>{tgt}</p:tgtEl><p:attrNameLst><p:attrName>style.visibility</p:attrName></p:attrNameLst></p:cBhvr><p:to><p:strVal val="visible"/></p:to></p:set>{tracks}</p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par>"#,
        id + 1,
        id + 2,
        id + 3,
    )
}

fn timing(spid: &str, preset: u32) -> String {
    let clicks: String = (0..3).map(|i| click(3 + i * 6, spid, i, preset)).collect();
    format!(
        r#"<p:timing><p:tnLst><p:par><p:cTn id="1" dur="indefinite" restart="never" nodeType="tmRoot"><p:childTnLst><p:seq concurrent="1" nextAc="seek"><p:cTn id="2" dur="indefinite" nodeType="mainSeq"><p:childTnLst>{clicks}</p:childTnLst></p:cTn><p:prevCondLst><p:cond evt="onPrev" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:prevCondLst><p:nextCondLst><p:cond evt="onNext" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:nextCondLst></p:seq></p:childTnLst></p:cTn></p:par></p:tnLst><p:bldLst><p:bldP spid="{spid}" grpId="0" build="p"/></p:bldLst></p:timing>"#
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

fn with_build(preset: u32) -> Vec<u8> {
    rewrite_slide(&deck(), |xml| {
        let at = xml.find("name=\"Box\"").expect("Box");
        let id_at = xml[..at].rfind("id=\"").expect("cNvPr id") + 4;
        let spid = &xml[id_at..id_at + xml[id_at..].find('"').unwrap()];
        let t = timing(spid, preset);
        // p:timing follows p:clrMapOvr / p:transition and precedes p:extLst (ECMA-376 §19.3.1.38).
        match xml.find("<p:extLst>") {
            Some(i) if i > xml.find("</p:cSld>").unwrap_or(0) => format!("{}{t}{}", &xml[..i], &xml[i..]),
            _ => xml.replacen("</p:sld>", &format!("{t}</p:sld>"), 1),
        }
    })
}

fn timing_of(xml: &str) -> &str {
    let s = xml.find("<p:timing>").expect("timing kept");
    &xml[s..xml[s..].find("</p:timing>").map(|e| s + e).expect("closed")]
}

/// Each paragraph's effect node, as the text between one `presetID="23"` and the next.
fn effect_nodes(t: &str) -> Vec<&str> {
    let starts: Vec<usize> = t.match_indices("presetID=\"23\"").map(|(i, _)| i).collect();
    starts.iter().enumerate().map(|(k, &s)| &t[s..starts.get(k + 1).copied().unwrap_or(t.len())]).collect()
}

fn assert_kept(xml: &str) {
    let t = timing_of(xml);
    assert!(!t.contains("filter=\"fade\""), "regenerated as a Fade: {t}");
    let nodes = effect_nodes(t);
    assert_eq!(nodes.len(), 3, "one effect node per paragraph: {t}");
    for (i, n) in nodes.iter().enumerate() {
        assert!(n.contains("presetSubtype=\"272\""), "paragraph {i}: {n}");
        assert_eq!(n.matches("<p:anim ").count(), 2, "paragraph {i} keeps both tracks: {n}");
        assert!(n.contains("2/3*#ppt_w") && n.contains("2/3*#ppt_h"), "paragraph {i}: {n}");
        let rg = format!("<p:pRg st=\"{i}\" end=\"{i}\"/>");
        assert!(n.contains(&rg), "paragraph {i} targets {rg}: {n}");
        let other = (0..3).filter(|j| *j != i).any(|j| n.contains(&format!("<p:pRg st=\"{j}\"")));
        assert!(!other, "paragraph {i} targets another paragraph: {n}");
    }
    let mut ids: Vec<&str> =
        t.match_indices("<p:cTn id=\"").map(|(i, m)| &t[i + m.len()..i + m.len() + t[i + m.len()..].find('"').unwrap()]).collect();
    let n = ids.len();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), n, "p:cTn ids must be unique: {t}");
}

#[test]
fn paragraph_build_of_an_unmodelled_preset_keeps_each_paragraphs_behaviours() {
    let p = deckcraft_pptx::import(&with_build(23)).expect("import");
    assert_kept(&slide_xml(&deckcraft_pptx::export(&p).expect("export")));
}

#[test]
fn kept_paragraph_behaviours_survive_a_second_round_trip() {
    let once = deckcraft_pptx::export(&deckcraft_pptx::import(&with_build(23)).expect("import")).expect("export");
    let twice = deckcraft_pptx::export(&deckcraft_pptx::import(&once).expect("reimport")).expect("export 2");
    assert_kept(&slide_xml(&twice));
}

/// Guard: a plain Fade by-paragraph build still folds into one by-paragraph animation and is written
/// as one Fade per paragraph.
#[test]
fn fade_paragraph_build_is_unchanged() {
    let p = deckcraft_pptx::import(&with_build(10)).expect("import");
    let a = &p.slides[0].animations;
    assert_eq!(a.len(), 1, "folded into one by-paragraph animation: {a:?}");
    let t = slide_xml(&deckcraft_pptx::export(&p).expect("export"));
    let t = timing_of(&t);
    assert_eq!(t.matches("filter=\"fade\"").count(), 3, "{t}");
    for i in 0..3 {
        assert!(t.contains(&format!("<p:pRg st=\"{i}\" end=\"{i}\"/>")), "{t}");
    }
}
