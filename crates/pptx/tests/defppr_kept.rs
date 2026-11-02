//! `a:defPPr` (default paragraph properties, ECMA-376 Part 1 §21.1.2.2.2) is the first child of every
//! list style (CT_TextListStyle §21.1.2.4.12). It must survive import -> export in the presentation's
//! default text style, the master text styles and shape `a:lstStyle`s, written before `a:lvl1pPr`.
//! NOTE FOR THE IMPLEMENTER: fixing a compile error in the helper code is fine, never the assertions.

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_model::{LayoutType, defaults};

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

fn part(bytes: &[u8], name: &str) -> String {
    let (_, d) = entries(bytes).into_iter().find(|(n, _)| n == name).unwrap_or_else(|| panic!("no {name}"));
    String::from_utf8(d).expect("utf8")
}

const PRES_DEF: &str = r#"<a:defPPr><a:defRPr lang="ja-JP"/></a:defPPr>"#;
const MASTER_DEF: &str = r#"<a:defPPr algn="ctr"><a:defRPr lang="ru-RU"/></a:defPPr>"#;
const SHAPE_LST: &str =
    r#"<a:lstStyle><a:defPPr algn="r"><a:lnSpc><a:spcPct val="90000"/></a:lnSpc><a:defRPr sz="2000" b="1"/></a:defPPr></a:lstStyle>"#;

/// Insert `inner` right after the opening tag `<tag>` (or expand `<tag/>`).
fn insert_first(xml: &str, tag: &str, inner: &str) -> String {
    let open = format!("<{tag}>");
    let empty = format!("<{tag}/>");
    if xml.contains(&open) {
        xml.replacen(&open, &format!("{open}{inner}"), 1)
    } else {
        assert!(xml.contains(&empty), "no {tag} in part");
        xml.replacen(&empty, &format!("{open}{inner}</{tag}>"), 1)
    }
}

fn source() -> Vec<u8> {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let slide = defaults::new_slide(&mut p, layout).expect("slide");
    p.slides.push(Arc::new(slide));
    let mut list = entries(&deckcraft_pptx::export(&p).expect("export"));
    let shape = format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="10" name="DefBox"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="914400" y="914400"/><a:ext cx="4572000" cy="914400"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr><p:txBody><a:bodyPr/>{SHAPE_LST}<a:p><a:r><a:rPr lang="en-US"/><a:t>Default props</a:t></a:r></a:p></p:txBody></p:sp></p:spTree>"#
    );
    let (mut pres, mut master, mut slide) = (false, false, false);
    for (n, d) in list.iter_mut() {
        let s = String::from_utf8(d.clone()).expect("utf8");
        if n == "ppt/presentation.xml" {
            *d = insert_first(&s, "p:defaultTextStyle", PRES_DEF).into_bytes();
            pres = true;
        } else if n == "ppt/slideMasters/slideMaster1.xml" {
            *d = insert_first(&s, "p:bodyStyle", MASTER_DEF).into_bytes();
            master = true;
        } else if n == "ppt/slides/slide1.xml" {
            assert!(s.contains("</p:spTree>"));
            *d = s.replacen("</p:spTree>", &shape, 1).into_bytes();
            slide = true;
        }
    }
    assert!(pres && master && slide, "parts missing");
    pack(&list)
}

/// The XML between `<tag` and its closing `</tag>`.
fn element<'a>(xml: &'a str, tag: &str) -> &'a str {
    let start = xml.find(&format!("<{tag}")).unwrap_or_else(|| panic!("no <{tag}"));
    let close = format!("</{tag}>");
    let end = xml[start..].find(&close).map(|e| start + e + close.len()).unwrap_or_else(|| panic!("no {close}"));
    &xml[start..end]
}

fn roundtrip(bytes: &[u8]) -> Vec<u8> {
    deckcraft_pptx::export(&deckcraft_pptx::import(bytes).expect("import")).expect("export")
}

/// `a:defPPr` is present and is the list style's first child.
fn assert_def_first(style: &str, what: &str) {
    let def = style.find("<a:defPPr").unwrap_or_else(|| panic!("{what}: defPPr lost: {style}"));
    if let Some(l1) = style.find("<a:lvl1pPr") {
        assert!(def < l1, "{what}: defPPr must come before lvl1pPr: {style}");
    }
    assert_eq!(style.matches("<a:defPPr").count(), 1, "{what}: one defPPr: {style}");
}

#[test]
fn default_text_style_keeps_def_ppr_language() {
    let once = roundtrip(&source());
    for (i, bytes) in [once.clone(), roundtrip(&once)].iter().enumerate() {
        let pres = part(bytes, "ppt/presentation.xml");
        let dts = element(&pres, "p:defaultTextStyle");
        assert_def_first(dts, &format!("defaultTextStyle pass {i}"));
        let def = element(dts, "a:defPPr");
        assert!(def.contains(r#"lang="ja-JP""#), "pass {i}: {def}");
    }
}

#[test]
fn master_body_style_keeps_def_ppr() {
    let once = roundtrip(&source());
    for (i, bytes) in [once.clone(), roundtrip(&once)].iter().enumerate() {
        let m = part(bytes, "ppt/slideMasters/slideMaster1.xml");
        let body = element(&m, "p:bodyStyle");
        assert_def_first(body, &format!("bodyStyle pass {i}"));
        let def = element(body, "a:defPPr");
        assert!(def.contains(r#"algn="ctr""#), "pass {i}: {def}");
        assert!(def.contains(r#"lang="ru-RU""#), "pass {i}: {def}");
    }
}

#[test]
fn shape_lst_style_keeps_def_ppr() {
    let once = roundtrip(&source());
    for (i, bytes) in [once.clone(), roundtrip(&once)].iter().enumerate() {
        let s = part(bytes, "ppt/slides/slide1.xml");
        let at = s.find(r#"name="DefBox""#).expect("shape kept");
        let lst = element(&s[at..], "a:lstStyle");
        assert_def_first(lst, &format!("shape lstStyle pass {i}"));
        let def = element(lst, "a:defPPr");
        assert!(def.contains(r#"algn="r""#), "pass {i}: {def}");
        assert!(def.contains(r#"<a:spcPct val="90000"/>"#), "pass {i}: {def}");
        assert!(def.contains(r#"sz="2000""#) && def.contains(r#"b="1""#), "pass {i}: {def}");
        // defPPr is not copied into level 1.
        assert!(!lst.contains("<a:lvl1pPr"), "pass {i}: defPPr must not become lvl1pPr: {lst}");
    }
}

#[test]
fn shape_def_ppr_does_not_change_paragraph_props() {
    // Preservation only: the shape's paragraph keeps no explicit alignment of its own.
    let once = roundtrip(&source());
    let s = part(&once, "ppt/slides/slide1.xml");
    let at = s.find(r#"name="DefBox""#).expect("shape kept");
    let body = element(&s[at..], "p:txBody");
    let para = element(body, "a:p");
    assert!(!para.contains("algn="), "paragraph got an explicit alignment: {para}");
}
