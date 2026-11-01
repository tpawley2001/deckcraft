//! Transitions on a slide layout and on the slide master (`p:transition`, ECMA-376 Part 1
//! §19.3.1.50) survive open and save.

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

/// Insert `t` right after the part's colour map element (`p:clrMapOvr` on a layout, `p:clrMap` on a
/// master), where the schema puts `p:transition`.
fn insert_after_clr_map(xml: &str, t: &str) -> String {
    for tag in ["</p:clrMapOvr>", "<p:clrMapOvr>", "<p:clrMap "] {
        if let Some(i) = xml.find(tag) {
            let end = if tag.starts_with("</") {
                i + tag.len()
            } else if tag == "<p:clrMapOvr>" {
                i + xml[i..].find("</p:clrMapOvr>").unwrap() + "</p:clrMapOvr>".len()
            } else {
                i + xml[i..].find("/>").unwrap() + 2
            };
            return format!("{}{t}{}", &xml[..end], &xml[end..]);
        }
    }
    // No colour map: after the common slide data.
    let i = xml.find("</p:cSld>").expect("cSld") + "</p:cSld>".len();
    format!("{}{t}{}", &xml[..i], &xml[i..])
}

const LAYOUT_T: &str = r#"<p:transition spd="med"><p:fade/></p:transition>"#;
const MASTER_T: &str = r#"<p:transition spd="med"><p:wipe dir="r"/></p:transition>"#;

fn with_transitions() -> Vec<u8> {
    let mut list = entries(&deck());
    for (n, d) in list.iter_mut() {
        let s = String::from_utf8_lossy(d).into_owned();
        if n.starts_with("ppt/slideLayouts/slideLayout") && n.ends_with(".xml") {
            *d = insert_after_clr_map(&s, LAYOUT_T).into_bytes();
        } else if n == "ppt/slideMasters/slideMaster1.xml" {
            *d = insert_after_clr_map(&s, MASTER_T).into_bytes();
        }
    }
    pack(&list)
}

#[test]
fn layout_and_master_transitions_survive_two_saves() {
    let p = deckcraft_pptx::import(&with_transitions()).expect("import");
    let once = deckcraft_pptx::export(&p).expect("export");
    let out = deckcraft_pptx::export(&deckcraft_pptx::import(&once).expect("reimport")).expect("export again");
    let list = entries(&out);
    let layouts_with_fade = list
        .iter()
        .filter(|(n, d)| n.starts_with("ppt/slideLayouts/slideLayout") && n.ends_with(".xml") && String::from_utf8_lossy(d).contains("<p:fade"))
        .count();
    assert!(layouts_with_fade >= 1, "no layout kept its fade");
    let master = list.iter().find(|(n, _)| n == "ppt/slideMasters/slideMaster1.xml").map(|(_, d)| String::from_utf8_lossy(d).into_owned()).unwrap();
    assert!(master.contains("<p:wipe") && master.contains("dir=\"r\""), "master lost its wipe");
    // The slide itself had none and must not gain one on save.
    let slide = list.iter().find(|(n, _)| n == "ppt/slides/slide1.xml").map(|(_, d)| String::from_utf8_lossy(d).into_owned()).unwrap();
    assert!(!slide.contains("<p:transition"), "{slide}");
}
