//! Lock attributes on shapes (ECMA-376 Part 1 §20.1.2.2.34 spLocks, §20.1.2.2.11 cxnSpLocks,
//! §20.1.2.2.22 grpSpLocks) survive open -> save -> save, not only PowerPoint's full Lock set.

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

const SP_PR: &str = r#"<p:spPr><a:xfrm><a:off x="914400" y="914400"/><a:ext cx="1828800" cy="914400"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr>"#;

fn sp(id: u32, name: &str, locks: &str, y: i64) -> String {
    let pr = SP_PR.replace("y=\"914400\"", &format!("y=\"{y}\""));
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="{name}"/><p:cNvSpPr>{locks}</p:cNvSpPr><p:nvPr/></p:nvSpPr>{pr}<p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US"/><a:t>{name}</a:t></a:r></a:p></p:txBody></p:sp>"#
    )
}

fn cxn() -> String {
    r#"<p:cxnSp><p:nvCxnSpPr><p:cNvPr id="30" name="Line A"/><p:cNvCxnSpPr><a:cxnSpLocks noMove="1" noChangeArrowheads="1"/></p:cNvCxnSpPr><p:nvPr/></p:nvCxnSpPr><p:spPr><a:xfrm><a:off x="914400" y="4572000"/><a:ext cx="1828800" cy="0"/></a:xfrm><a:prstGeom prst="line"><a:avLst/></a:prstGeom><a:ln w="12700"><a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:ln></p:spPr></p:cxnSp>"#.to_string()
}

fn grp() -> String {
    format!(
        r#"<p:grpSp><p:nvGrpSpPr><p:cNvPr id="40" name="Group A"/><p:cNvGrpSpPr><a:grpSpLocks noUngrp="1" noChangeAspect="1"/></p:cNvGrpSpPr><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x="4572000" y="914400"/><a:ext cx="1828800" cy="914400"/><a:chOff x="4572000" y="914400"/><a:chExt cx="1828800" cy="914400"/></a:xfrm></p:grpSpPr>{}{}</p:grpSp>"#,
        sp(41, "Child A", "", 914400).replace("x=\"914400\"", "x=\"4572000\""),
        sp(42, "Child B", "", 1371600).replace("x=\"914400\"", "x=\"4572000\"").replace("cy=\"914400\"", "cy=\"457200\"")
    )
}

const FULL_LOCK: &str = r#"<a:spLocks noGrp="1" noRot="1" noMove="1" noResize="1" noEditPoints="1" noAdjustHandles="1" noChangeArrowheads="1" noChangeShapeType="1" noChangeAspect="1"/>"#;

fn with_locks() -> Vec<u8> {
    let mut list = entries(&deck());
    for (n, d) in list.iter_mut() {
        if n == "ppt/slides/slide1.xml" {
            let body = format!(
                "{}{}{}{}{}{}</p:spTree>",
                sp(10, "Aspect Box", r#"<a:spLocks noChangeAspect="1"/>"#, 914400),
                sp(11, "Fixed Text", r#"<a:spLocks noTextEdit="1" noSelect="1"/>"#, 2057400),
                sp(12, "Plain Box", "", 3200400),
                sp(13, "Locked Box", FULL_LOCK, 5486400),
                cxn(),
                grp()
            );
            *d = String::from_utf8(d.clone()).unwrap().replacen("</p:spTree>", &body, 1).into_bytes();
        }
    }
    pack(&list)
}

fn saved_twice() -> String {
    let once = deckcraft_pptx::export(&deckcraft_pptx::import(&with_locks()).expect("import")).expect("export");
    let out = deckcraft_pptx::export(&deckcraft_pptx::import(&once).expect("reimport")).expect("export again");
    entries(&out).into_iter().find(|(n, _)| n == "ppt/slides/slide1.xml").map(|(_, d)| String::from_utf8(d).unwrap()).expect("slide1.xml")
}

/// The lock element (`<a:{tag} .../>`) in the non-visual properties of the object named `name`.
fn lock_el(xml: &str, name: &str, tag: &str) -> Option<String> {
    let at = xml.find(&format!("name=\"{name}\"")).unwrap_or_else(|| panic!("{name} missing: {xml}"));
    let nv_end =
        at + xml[at..].find("</p:nvSpPr>").into_iter().chain(xml[at..].find("</p:nvCxnSpPr>")).chain(xml[at..].find("</p:nvGrpSpPr>")).min()?;
    let nv = &xml[at..nv_end];
    let s = nv.find(&format!("<a:{tag}"))?;
    let e = s + nv[s..].find('>')?;
    Some(nv[s..=e].to_string())
}

fn has(el: &str, attr: &str) -> bool {
    el.contains(&format!("{attr}=\"1\"")) || el.contains(&format!("{attr}=\"true\""))
}

#[test]
fn lone_no_change_aspect_kept() {
    let xml = saved_twice();
    let l = lock_el(&xml, "Aspect Box", "spLocks").unwrap_or_else(|| panic!("spLocks lost: {xml}"));
    assert!(has(&l, "noChangeAspect"), "{l}");
    for a in ["noMove", "noResize", "noRot", "noTextEdit", "noSelect"] {
        assert!(!has(&l, a), "{a} invented: {l}");
    }
}

#[test]
fn no_text_edit_and_no_select_kept() {
    let xml = saved_twice();
    let l = lock_el(&xml, "Fixed Text", "spLocks").unwrap_or_else(|| panic!("spLocks lost: {xml}"));
    assert!(has(&l, "noTextEdit") && has(&l, "noSelect"), "{l}");
    assert!(!has(&l, "noChangeAspect") && !has(&l, "noMove"), "{l}");
}

#[test]
fn unlocked_shape_gets_no_locks() {
    let xml = saved_twice();
    if let Some(l) = lock_el(&xml, "Plain Box", "spLocks") {
        assert!(!l.contains("=\"1\"") && !l.contains("=\"true\""), "{l}");
    }
}

#[test]
fn full_lock_keeps_its_extra_aspect_flag() {
    let xml = saved_twice();
    let l = lock_el(&xml, "Locked Box", "spLocks").unwrap_or_else(|| panic!("spLocks lost: {xml}"));
    for a in ["noGrp", "noRot", "noMove", "noResize", "noEditPoints", "noAdjustHandles", "noChangeArrowheads", "noChangeShapeType", "noChangeAspect"]
    {
        assert!(has(&l, a), "{a}: {l}");
    }
}

#[test]
fn connector_partial_locks_kept() {
    let xml = saved_twice();
    let l = lock_el(&xml, "Line A", "cxnSpLocks").unwrap_or_else(|| panic!("cxnSpLocks lost: {xml}"));
    assert!(has(&l, "noMove") && has(&l, "noChangeArrowheads"), "{l}");
    assert!(!has(&l, "noResize") && !l.contains("noTextEdit"), "{l}");
}

#[test]
fn group_partial_locks_kept() {
    let xml = saved_twice();
    let l = lock_el(&xml, "Group A", "grpSpLocks").unwrap_or_else(|| panic!("grpSpLocks lost: {xml}"));
    assert!(has(&l, "noUngrp") && has(&l, "noChangeAspect"), "{l}");
    assert!(!has(&l, "noMove") && !l.contains("noTextEdit"), "{l}");
}
