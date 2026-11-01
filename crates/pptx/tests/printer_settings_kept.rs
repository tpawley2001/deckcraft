//! The presentation's printer settings part (ECMA-376 Part 1 §13.3.11) is kept byte for byte.

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_model::{LayoutType, defaults};

const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/printerSettings";
const CT: &str = "application/vnd.openxmlformats-officedocument.presentationml.printerSettings";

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

fn blob() -> Vec<u8> {
    (0..1200u32).map(|i| (i * 7 % 251) as u8).collect()
}

fn with_printer_settings() -> Vec<u8> {
    let mut list = entries(&deck());
    for (n, d) in list.iter_mut() {
        if n == "ppt/_rels/presentation.xml.rels" {
            let rel = format!(r#"<Relationship Id="rIdPrn" Type="{REL}" Target="printerSettings/printerSettings1.bin"/></Relationships>"#);
            *d = String::from_utf8(d.clone()).unwrap().replacen("</Relationships>", &rel, 1).into_bytes();
        } else if n == "[Content_Types].xml" {
            let o = format!(r#"<Override PartName="/ppt/printerSettings/printerSettings1.bin" ContentType="{CT}"/></Types>"#);
            *d = String::from_utf8(d.clone()).unwrap().replacen("</Types>", &o, 1).into_bytes();
        }
    }
    list.push(("ppt/printerSettings/printerSettings1.bin".into(), blob()));
    pack(&list)
}

#[test]
fn printer_settings_survive_two_saves() {
    let once = deckcraft_pptx::export(&deckcraft_pptx::import(&with_printer_settings()).expect("import")).expect("export");
    let out = deckcraft_pptx::export(&deckcraft_pptx::import(&once).expect("reimport")).expect("export again");
    let list = entries(&out);
    let rels = list.iter().find(|(n, _)| n == "ppt/_rels/presentation.xml.rels").map(|(_, d)| String::from_utf8_lossy(d).into_owned()).unwrap();
    let rel = rels.split("<Relationship ").find(|r| r.contains(REL)).expect("printerSettings relationship");
    let target = rel.split("Target=\"").nth(1).and_then(|t| t.split('"').next()).unwrap();
    let name = format!("ppt/{}", target.trim_start_matches('/').trim_start_matches("ppt/"));
    let bytes = list.iter().find(|(n, _)| *n == name).map(|(_, d)| d.clone()).unwrap_or_else(|| panic!("{name} missing"));
    assert_eq!(bytes, blob());
    let ct = list.iter().find(|(n, _)| n == "[Content_Types].xml").map(|(_, d)| String::from_utf8_lossy(d).into_owned()).unwrap();
    assert!(ct.contains(&format!("PartName=\"/{name}\"")) && ct.contains(CT), "{ct}");
}

#[test]
fn deck_without_printer_settings_writes_none() {
    let out = deckcraft_pptx::export(&deckcraft_pptx::import(&deck()).expect("import")).expect("export");
    assert!(!entries(&out).iter().any(|(n, _)| n.contains("printerSettings")));
}
