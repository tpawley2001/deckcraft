//! A theme's custom colours (`a:custClrLst`, ECMA-376 Part 1 §20.1.6.3) and its own extension list
//! (`thm15:themeFamily`) are written back after `a:objectDefaults`/`a:extraClrSchemeLst`, in schema order.

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_model::{LayoutType, defaults};

const THEME: &str = "ppt/theme/theme1.xml";
const CUST: &str = r#"<a:custClrLst><a:custClr name="Brand Teal"><a:srgbClr val="006A51"/></a:custClr><a:custClr name="Brand Rose"><a:srgbClr val="F5CACA"/></a:custClr></a:custClrLst>"#;
const EXT: &str = r#"<a:extLst><a:ext uri="{05A4C25C-085E-4340-85A3-A5531E510DB2}"><thm15:themeFamily xmlns:thm15="http://schemas.microsoft.com/office/thememl/2012/main" name="Test Theme" id="{62F939B6-93AF-4DB8-9C6B-D6C7DFDC589F}" vid="{4A3C46E8-61CC-4603-A589-7422A47A8E4A}"/></a:ext></a:extLst>"#;

fn deck() -> Vec<u8> {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let slide = defaults::new_slide(&mut p, layout).expect("slide");
    p.slides.push(Arc::new(slide));
    deckcraft_pptx::export(&p).expect("export")
}

fn rewrite(bytes: &[u8], name: &str, f: impl Fn(&str) -> String) -> Vec<u8> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..zip.len() {
        let mut e = zip.by_index(i).expect("entry");
        let n = e.name().to_string();
        let mut d = vec![];
        e.read_to_end(&mut d).expect("read");
        if n == name {
            d = f(&String::from_utf8(d).unwrap()).into_bytes();
        }
        out.start_file(&n, zip::write::SimpleFileOptions::default()).expect("start");
        out.write_all(&d).expect("write");
    }
    out.finish().expect("finish").into_inner()
}

fn part(bytes: &[u8], name: &str) -> String {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut s = String::new();
    zip.by_name(name).expect(name).read_to_string(&mut s).expect("read");
    s
}

/// `deck()` whose theme1.xml ends `... {tail}</a:theme>`, with `tail` replacing everything after
/// `</a:themeElements>`.
fn with_tail(tail: &str) -> Vec<u8> {
    rewrite(&deck(), THEME, |xml| {
        let a = xml.find("</a:themeElements>").expect("themeElements") + "</a:themeElements>".len();
        let b = xml.rfind("</a:theme>").expect("/theme");
        format!("{}{tail}{}", &xml[..a], &xml[b..])
    })
}

fn saved_theme(src: &[u8]) -> String {
    let p = deckcraft_pptx::import(src).expect("import");
    part(&deckcraft_pptx::export(&p).expect("export"), THEME)
}

fn at(hay: &str, needle: &str) -> usize {
    hay.find(needle).unwrap_or_else(|| panic!("{needle} missing from {hay}"))
}

#[test]
fn custom_colours_and_family_kept_in_order() {
    let xml = saved_theme(&with_tail(&format!("<a:objectDefaults/><a:extraClrSchemeLst/>{CUST}{EXT}")));
    for c in [
        r#"name="Brand Teal""#,
        r#"name="Brand Rose""#,
        r#"val="006A51""#,
        r#"val="F5CACA""#,
        r#"name="Test Theme""#,
        "{62F939B6-93AF-4DB8-9C6B-D6C7DFDC589F}",
    ] {
        at(&xml, c);
    }
    let order = [
        at(&xml, "</a:themeElements>"),
        at(&xml, "<a:objectDefaults"),
        at(&xml, "<a:extraClrSchemeLst"),
        at(&xml, "<a:custClrLst"),
        at(&xml, "themeFamily"),
    ];
    assert!(order.windows(2).all(|w| w[0] < w[1]), "order {order:?}: {xml}");
}

#[test]
fn missing_object_defaults_still_come_first() {
    // A theme with only custom colours and the family: the empty elements the writer adds go before them.
    let xml = saved_theme(&with_tail(&format!("{CUST}{EXT}")));
    at(&xml, r#"name="Brand Teal""#);
    let od = at(&xml, "<a:objectDefaults");
    assert!(od < at(&xml, "<a:custClrLst"), "objectDefaults after custClrLst: {xml}");
    if let Some(ex) = xml.find("<a:extraClrSchemeLst") {
        assert!(ex < at(&xml, "<a:custClrLst"), "extraClrSchemeLst after custClrLst: {xml}");
    }
}

#[test]
fn stable_over_two_saves() {
    let src = with_tail(&format!("<a:objectDefaults/><a:extraClrSchemeLst/>{CUST}{EXT}"));
    let once = deckcraft_pptx::export(&deckcraft_pptx::import(&src).expect("import")).expect("export");
    let twice = deckcraft_pptx::export(&deckcraft_pptx::import(&once).expect("import")).expect("export");
    assert_eq!(part(&once, THEME), part(&twice, THEME));
    at(&part(&twice, THEME), "Brand Rose");
}
