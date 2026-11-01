//! A chart animated element by element (PowerPoint's Effect Options "By element in category") or
//! as one object keeps its `p:bldGraphic` and one shared `grpId` when the deck is saved again
//! (ECMA-376 Part 1 §19.5.15 bldGraphic, §19.5.33 cTn grpId).

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_geom::Xfrm;
use deckcraft_model::chart::{Chart, ChartType};
use deckcraft_model::{LayoutType, Shape, ShapeId, ShapeKind, defaults};

fn deck() -> Vec<u8> {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let mut slide = defaults::new_slide(&mut p, layout).expect("slide");
    let chart = Shape {
        id: ShapeId(p.alloc_id().expect("id")),
        name: "Sales Chart".into(),
        xfrm: Some(Xfrm::new(100.0, 100.0, 400.0, 300.0)),
        kind: ShapeKind::Chart(Box::new(Chart::sample(ChartType::Column))),
        ..Default::default()
    };
    slide.shapes.push(chart);
    p.slides.push(Arc::new(slide));
    deckcraft_pptx::export(&p).expect("export")
}

/// One click effect (Box In) on chart element `tgt`, in build group `grp`.
fn effect(id: u32, spid: &str, grp: u32, tgt: &str) -> String {
    let (a, b, c) = (id, id + 1, id + 2);
    format!(
        r#"<p:par><p:cTn id="{a}" fill="hold"><p:stCondLst><p:cond delay="indefinite"/></p:stCondLst><p:childTnLst><p:par><p:cTn id="{b}" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:par><p:cTn id="{c}" presetID="4" presetClass="entr" presetSubtype="16" fill="hold" grpId="{grp}" nodeType="clickEffect"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:set><p:cBhvr><p:cTn id="{}" dur="1" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst></p:cTn><p:tgtEl><p:spTgt spid="{spid}">{tgt}</p:spTgt></p:tgtEl><p:attrNameLst><p:attrName>style.visibility</p:attrName></p:attrNameLst></p:cBhvr><p:to><p:strVal val="visible"/></p:to></p:set><p:animEffect transition="in" filter="box(in)"><p:cBhvr><p:cTn id="{}" dur="500"/><p:tgtEl><p:spTgt spid="{spid}">{tgt}</p:spTgt></p:tgtEl></p:cBhvr></p:animEffect></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par>"#,
        id + 3,
        id + 4
    )
}

fn chart_el(series: i32, category: i32, step: &str) -> String {
    format!(r#"<p:graphicEl><a:chart seriesIdx="{series}" categoryIdx="{category}" bldStep="{step}"/></p:graphicEl>"#)
}

fn timing(effects: &str, bld: &str) -> String {
    format!(
        r#"<p:timing><p:tnLst><p:par><p:cTn id="1" dur="indefinite" restart="never" nodeType="tmRoot"><p:childTnLst><p:seq concurrent="1" nextAc="seek"><p:cTn id="2" dur="indefinite" nodeType="mainSeq"><p:childTnLst>{effects}</p:childTnLst></p:cTn><p:prevCondLst><p:cond evt="onPrev" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:prevCondLst><p:nextCondLst><p:cond evt="onNext" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:nextCondLst></p:seq></p:childTnLst></p:cTn></p:par></p:tnLst><p:bldLst>{bld}</p:bldLst></p:timing>"#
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

/// The chart frame's `cNvPr id` in a saved slide.
fn chart_spid(xml: &str) -> String {
    let at = xml.find("name=\"Sales Chart\"").expect("chart frame");
    let id_at = xml[..at].rfind("id=\"").expect("cNvPr id") + 4;
    xml[id_at..id_at + xml[id_at..].find('"').unwrap()].to_string()
}

/// `deck()` with PowerPoint-shaped timing: `effects(spid)` and the `bldLst` content `bld(spid)`.
fn with_timing(effects: impl Fn(&str) -> String, bld: impl Fn(&str) -> String) -> Vec<u8> {
    rewrite_slide(&deck(), |xml| {
        let spid = chart_spid(xml);
        // p:timing follows p:clrMapOvr / p:transition and precedes p:extLst (ECMA-376 §19.3.1.38).
        let t = timing(&effects(&spid), &bld(&spid));
        match xml.find("<p:extLst>") {
            Some(i) if i > xml.find("</p:cSld>").unwrap_or(0) => format!("{}{t}{}", &xml[..i], &xml[i..]),
            _ => xml.replacen("</p:sld>", &format!("{t}</p:sld>"), 1),
        }
    })
}

fn by_category(spid: &str) -> String {
    [
        effect(3, spid, 0, &chart_el(-3, -3, "gridLegend")),
        effect(10, spid, 0, &chart_el(0, 0, "ptInCategory")),
        effect(20, spid, 0, &chart_el(1, 0, "ptInCategory")),
    ]
    .concat()
}

fn round_trip(bytes: &[u8]) -> String {
    let p = deckcraft_pptx::import(bytes).expect("import");
    slide_xml(&deckcraft_pptx::export(&p).expect("export"))
}

/// Every `grpId` written on an effect `p:cTn` (not the bldLst entries).
fn effect_grp_ids(xml: &str) -> Vec<String> {
    let tn = &xml[xml.find("<p:tnLst>").expect("tnLst")..xml.find("</p:tnLst>").expect("/tnLst")];
    tn.match_indices("grpId=\"").map(|(i, _)| tn[i + 7..i + 7 + tn[i + 7..].find('"').unwrap()].to_string()).collect()
}

/// The `p:bldLst` element, or "" when there is none.
fn bld_lst(xml: &str) -> &str {
    match (xml.find("<p:bldLst>"), xml.find("</p:bldLst>")) {
        (Some(a), Some(b)) => &xml[a..b + "</p:bldLst>".len()],
        _ => "",
    }
}

#[test]
fn by_element_in_category_stays_one_build() {
    let src = with_timing(by_category, |s| {
        format!(r#"<p:bldGraphic spid="{s}" grpId="0"><p:bldSub><a:bldChart bld="categoryEl"/></p:bldSub></p:bldGraphic>"#)
    });
    let xml = round_trip(&src);
    let spid = chart_spid(&xml);
    let grps = effect_grp_ids(&xml);
    assert_eq!(grps.len(), 3, "three effects: {xml}");
    assert!(grps.iter().all(|g| *g == grps[0]), "one shared grpId, got {grps:?}");
    let want = format!(
        r#"<p:bldLst><p:bldGraphic spid="{spid}" grpId="{}"><p:bldSub><a:bldChart bld="categoryEl"/></p:bldSub></p:bldGraphic></p:bldLst>"#,
        grps[0]
    );
    assert_eq!(bld_lst(&xml), want);
    // The element targets are still there.
    assert_eq!(xml.matches("bldStep=\"ptInCategory\"").count(), 4, "{xml}");
}

#[test]
fn as_one_object_keeps_bld_as_one() {
    let src = with_timing(|s| effect(3, s, 0, ""), |s| format!(r#"<p:bldGraphic spid="{s}" grpId="0"><p:bldAsOne/></p:bldGraphic>"#));
    let xml = round_trip(&src);
    let spid = chart_spid(&xml);
    let grps = effect_grp_ids(&xml);
    assert_eq!(grps.len(), 1, "{xml}");
    assert_eq!(bld_lst(&xml), format!(r#"<p:bldLst><p:bldGraphic spid="{spid}" grpId="{}"><p:bldAsOne/></p:bldGraphic></p:bldLst>"#, grps[0]));
}

#[test]
fn ui_expand_and_series_build_kept() {
    let effects = |s: &str| [effect(3, s, 0, &chart_el(-3, -3, "gridLegend")), effect(10, s, 0, &chart_el(0, 0, "ptInSeries"))].concat();
    let src = with_timing(effects, |s| {
        format!(r#"<p:bldGraphic spid="{s}" grpId="0" uiExpand="1"><p:bldSub><a:bldChart bld="seriesEl"/></p:bldSub></p:bldGraphic>"#)
    });
    let xml = round_trip(&src);
    let bld = bld_lst(&xml);
    assert!(bld.contains("uiExpand=\"1\""), "{bld}");
    assert!(bld.contains(r#"<a:bldChart bld="seriesEl"/>"#), "{bld}");
}

#[test]
fn saving_twice_is_stable() {
    let src = with_timing(by_category, |s| {
        format!(r#"<p:bldGraphic spid="{s}" grpId="0"><p:bldSub><a:bldChart bld="categoryEl"/></p:bldSub></p:bldGraphic>"#)
    });
    let once = deckcraft_pptx::export(&deckcraft_pptx::import(&src).expect("import")).expect("export");
    let twice = deckcraft_pptx::export(&deckcraft_pptx::import(&once).expect("import")).expect("export");
    let t = |x: &str| x[x.find("<p:timing>").expect("timing")..].to_string();
    assert_eq!(t(&slide_xml(&once)), t(&slide_xml(&twice)));
}

#[test]
fn deleting_every_effect_drops_the_build() {
    let src = with_timing(by_category, |s| {
        format!(r#"<p:bldGraphic spid="{s}" grpId="0"><p:bldSub><a:bldChart bld="categoryEl"/></p:bldSub></p:bldGraphic>"#)
    });
    let mut p = deckcraft_pptx::import(&src).expect("import");
    let mut slide = (*p.slides[0]).clone();
    assert!(!slide.animations.is_empty(), "effects read");
    slide.animations.clear();
    p.slides[0] = Arc::new(slide);
    let xml = slide_xml(&deckcraft_pptx::export(&p).expect("export"));
    assert!(!xml.contains("bldGraphic"), "{xml}");
}

#[test]
fn deleting_some_effects_keeps_the_build_for_the_rest() {
    let src = with_timing(by_category, |s| {
        format!(r#"<p:bldGraphic spid="{s}" grpId="0"><p:bldSub><a:bldChart bld="categoryEl"/></p:bldSub></p:bldGraphic>"#)
    });
    let mut p = deckcraft_pptx::import(&src).expect("import");
    let mut slide = (*p.slides[0]).clone();
    let n = slide.animations.len();
    assert!(n >= 2, "effects read: {n}");
    slide.animations.truncate(n - 1);
    p.slides[0] = Arc::new(slide);
    let xml = slide_xml(&deckcraft_pptx::export(&p).expect("export"));
    let grps = effect_grp_ids(&xml);
    assert!(grps.iter().all(|g| *g == grps[0]), "one shared grpId, got {grps:?}");
    assert_eq!(bld_lst(&xml).matches("<p:bldGraphic ").count(), 1, "{xml}");
}
