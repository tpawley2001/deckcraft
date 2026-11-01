//! Theme colour slots defined as system colours (ECMA-376 Part 1 §20.1.2.3.33 `a:sysClr`) are
//! written back as system colours, with their last computed value, not flattened to `a:srgbClr`.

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

/// Replace the content of `<a:{slot}>...</a:{slot}>` inside the theme's clrScheme.
fn set_slot(xml: &str, slot: &str, inner: &str) -> String {
    let open = format!("<a:{slot}>");
    let close = format!("</a:{slot}>");
    let s = xml.find(&open).unwrap_or_else(|| panic!("{open} missing in theme"));
    let e = s + xml[s..].find(&close).expect("close");
    format!("{}{open}{inner}{}", &xml[..s], &xml[e..])
}

fn slot<'a>(xml: &'a str, slot: &str) -> &'a str {
    let open = format!("<a:{slot}>");
    let s = xml.find(&open).unwrap_or_else(|| panic!("{open} missing: {xml}")) + open.len();
    let e = s + xml[s..].find(&format!("</a:{slot}>")).expect("close");
    &xml[s..e]
}

fn themes(bytes: &[u8]) -> Vec<(String, String)> {
    entries(bytes)
        .into_iter()
        .filter(|(n, _)| n.starts_with("ppt/theme/theme") && n.ends_with(".xml"))
        .map(|(n, d)| (n, String::from_utf8(d).unwrap()))
        .collect()
}

fn with_system_colors() -> Vec<u8> {
    let mut list = entries(&deck());
    for (n, d) in list.iter_mut() {
        if n.starts_with("ppt/theme/theme") && n.ends_with(".xml") {
            let mut x = String::from_utf8(d.clone()).unwrap();
            x = set_slot(&x, "dk1", r#"<a:sysClr val="windowText" lastClr="1F1F1F"/>"#);
            x = set_slot(&x, "lt1", r#"<a:sysClr val="window" lastClr="FFFFFF"/>"#);
            x = set_slot(&x, "dk2", r#"<a:srgbClr val="44546A"/>"#);
            *d = x.into_bytes();
        }
    }
    pack(&list)
}

fn attr<'a>(el: &'a str, name: &str) -> Option<&'a str> {
    let k = format!("{name}=\"");
    let s = el.find(&k)? + k.len();
    Some(&el[s..s + el[s..].find('"')?])
}

#[test]
fn system_colour_slots_survive_two_saves() {
    let once = deckcraft_pptx::export(&deckcraft_pptx::import(&with_system_colors()).expect("import")).expect("export");
    let out = deckcraft_pptx::export(&deckcraft_pptx::import(&once).expect("reimport")).expect("export again");
    let ts = themes(&out);
    assert!(!ts.is_empty());
    for (n, x) in &ts {
        if !x.contains("<a:clrScheme") {
            continue;
        }
        let dk1 = slot(x, "dk1");
        assert!(dk1.starts_with("<a:sysClr"), "{n} dk1: {dk1}");
        assert_eq!(attr(dk1, "val"), Some("windowText"), "{n} dk1: {dk1}");
        assert_eq!(attr(dk1, "lastClr").map(str::to_ascii_uppercase).as_deref(), Some("1F1F1F"), "{n} dk1: {dk1}");
        let lt1 = slot(x, "lt1");
        assert!(lt1.starts_with("<a:sysClr"), "{n} lt1: {lt1}");
        assert_eq!(attr(lt1, "val"), Some("window"), "{n} lt1: {lt1}");
        assert_eq!(attr(lt1, "lastClr").map(str::to_ascii_uppercase).as_deref(), Some("FFFFFF"), "{n} lt1: {lt1}");
        let dk2 = slot(x, "dk2");
        assert!(dk2.starts_with("<a:srgbClr") && dk2.to_ascii_uppercase().contains("44546A"), "{n} dk2: {dk2}");
    }
}

#[test]
fn system_colour_still_renders_its_last_value() {
    let p = deckcraft_pptx::import(&with_system_colors()).expect("import");
    let m = &p.masters[0];
    let dk1 = m.theme.colors.get(deckcraft_model::SchemeSlot::Dk1);
    assert_eq!((dk1.r, dk1.g, dk1.b), (0x1F, 0x1F, 0x1F));
}

#[test]
fn default_deck_theme_unchanged() {
    let before = themes(&deck());
    let after = themes(&deckcraft_pptx::export(&deckcraft_pptx::import(&deck()).expect("import")).expect("export"));
    for ((_, a), (_, b)) in before.iter().zip(after.iter()) {
        if a.contains("<a:clrScheme") {
            assert_eq!(slot(a, "dk1"), slot(b, "dk1"));
            assert_eq!(slot(a, "lt1"), slot(b, "lt1"));
        }
    }
}
