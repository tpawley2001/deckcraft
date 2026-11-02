//! PowerPoint flags DeckCraft doesn't act on yet survive open and save: the slide size name
//! (`p:sldSz/@type`, ECMA-376 Part 1 §19.2.1.36), presentation options (`p:presentation`
//! §19.2.1.26), `userDrawn` on layouts and shapes (§19.3.1.39, §19.3.1.33), a shape's
//! black-and-white mode (`p:spPr/@bwMode`, §19.3.1.44) and `a:bodyPr/@compatLnSpc` (§21.1.2.1.1).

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

fn set(list: &mut [(String, Vec<u8>)], name: &str, xml: String) {
    let e = list.iter_mut().find(|(n, _)| n == name).expect("part");
    e.1 = xml.into_bytes();
}

/// Insert `attrs` (with a leading space) right after the first `<tag` that is followed by a space,
/// `>` or `/`.
fn add_attrs(xml: &str, tag: &str, attrs: &str) -> String {
    let at = xml
        .match_indices(tag)
        .map(|(i, _)| i + tag.len())
        .find(|&j| matches!(xml.as_bytes().get(j), Some(b' ' | b'>' | b'/')))
        .unwrap_or_else(|| panic!("no {tag}"));
    format!("{}{attrs}{}", &xml[..at], &xml[at..])
}

/// Every start tag `<tag ...>` in the part, attributes included.
fn tags<'a>(xml: &'a str, tag: &str) -> Vec<&'a str> {
    xml.match_indices(tag)
        .filter(|(i, _)| matches!(xml.as_bytes().get(i + tag.len()), Some(b' ' | b'>' | b'/')))
        .map(|(i, _)| &xml[i..i + xml[i..].find('>').expect("tag end")])
        .collect()
}

fn first_part(list: &[(String, Vec<u8>)], prefix: &str) -> String {
    let mut names: Vec<&String> = list.iter().map(|(n, _)| n).filter(|n| n.starts_with(prefix) && n.ends_with(".xml")).collect();
    names.sort();
    names.first().map(|s| (*s).clone()).unwrap_or_else(|| panic!("no {prefix} part"))
}

const LAYOUT: &str = "ppt/slideLayouts/";
const MASTER: &str = "ppt/slideMasters/";

/// A deck as PowerPoint writes it: 4:3 "On-screen Show" size and every flag set on the master,
/// the first layout and their first shape.
fn fixture() -> Vec<u8> {
    let mut list = entries(&deck());
    let pres = text(&list, "ppt/presentation.xml");
    let start = pres.find("<p:sldSz ").expect("sldSz");
    let end = start + pres[start..].find("/>").expect("sldSz end") + 2;
    let pres = format!(r#"{}<p:sldSz cx="9144000" cy="6858000" type="screen4x3"/>{}"#, &pres[..start], &pres[end..]);
    let pres = add_attrs(&pres, "<p:presentation", r#" showSpecialPlsOnTitleSld="0" autoCompressPictures="0" strictFirstAndLastChars="0""#);
    set(&mut list, "ppt/presentation.xml", pres);

    let layout = first_part(&list, LAYOUT);
    let xml = add_attrs(&text(&list, &layout), "<p:sldLayout", r#" userDrawn="1""#);
    set(&mut list, &layout, xml);

    let master = first_part(&list, MASTER);
    let xml = text(&list, &master);
    let xml = add_attrs(&xml, "<p:nvPr", r#" userDrawn="1""#);
    let xml = add_attrs(&xml, "<p:spPr", r#" bwMode="gray""#);
    let xml = add_attrs(&xml, "<a:bodyPr", r#" compatLnSpc="1""#);
    set(&mut list, &master, xml);
    pack(&list)
}

/// Open and save twice, so a value that only survives the first save also fails.
fn round_trip(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    let once = deckcraft_pptx::export(&deckcraft_pptx::import(bytes).expect("import")).expect("export");
    entries(&deckcraft_pptx::export(&deckcraft_pptx::import(&once).expect("reimport")).expect("export again"))
}

#[test]
fn slide_size_name_is_kept_while_the_size_is_unchanged() {
    let list = round_trip(&fixture());
    let pres = text(&list, "ppt/presentation.xml");
    let sz = tags(&pres, "<p:sldSz");
    assert_eq!(sz.len(), 1, "{pres}");
    assert!(sz[0].contains(r#"cx="9144000""#) && sz[0].contains(r#"cy="6858000""#), "{}", sz[0]);
    assert!(sz[0].contains(r#"type="screen4x3""#), "slide size name lost: {}", sz[0]);
}

#[test]
fn slide_size_name_is_dropped_when_the_size_changes() {
    let mut p = deckcraft_pptx::import(&fixture()).expect("import");
    p.slide_size.width = 960.0;
    p.slide_size.height = 540.0;
    let list = entries(&deckcraft_pptx::export(&p).expect("export"));
    let pres = text(&list, "ppt/presentation.xml");
    let sz = tags(&pres, "<p:sldSz");
    assert!(sz[0].contains(r#"cx="12192000""#), "{}", sz[0]);
    assert!(!sz[0].contains("type="), "a 16:9 deck must not claim screen4x3: {}", sz[0]);
}

#[test]
fn new_decks_write_no_slide_size_name() {
    let list = entries(&deck());
    let pres = text(&list, "ppt/presentation.xml");
    assert!(!tags(&pres, "<p:sldSz")[0].contains("type="), "{pres}");
}

#[test]
fn presentation_options_are_kept() {
    let list = round_trip(&fixture());
    let pres = text(&list, "ppt/presentation.xml");
    let root = tags(&pres, "<p:presentation");
    assert_eq!(root.len(), 1);
    for a in [r#"showSpecialPlsOnTitleSld="0""#, r#"autoCompressPictures="0""#, r#"strictFirstAndLastChars="0""#] {
        assert!(root[0].contains(a), "{a} lost: {}", root[0]);
    }
}

#[test]
fn user_drawn_layout_and_shape_flags_are_kept() {
    let list = round_trip(&fixture());
    let layout = text(&list, &first_part(&list, LAYOUT));
    assert!(tags(&layout, "<p:sldLayout")[0].contains(r#"userDrawn="1""#), "layout userDrawn lost");
    let master = text(&list, &first_part(&list, MASTER));
    let nv = tags(&master, "<p:nvPr");
    assert_eq!(nv.iter().filter(|t| t.contains(r#"userDrawn="1""#)).count(), 1, "{nv:?}");
}

#[test]
fn black_and_white_mode_and_compatible_line_spacing_are_kept() {
    let list = round_trip(&fixture());
    let master = text(&list, &first_part(&list, MASTER));
    let sp = tags(&master, "<p:spPr");
    assert_eq!(sp.iter().filter(|t| t.contains(r#"bwMode="gray""#)).count(), 1, "{sp:?}");
    let body = tags(&master, "<a:bodyPr");
    assert_eq!(body.iter().filter(|t| t.contains(r#"compatLnSpc="1""#)).count(), 1, "{body:?}");
}
