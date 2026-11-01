//! `p:hf` flags read in both xsd:boolean spellings, and kept on the handout master.

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_model::{HeaderFooterFlags, Master, defaults};

fn rewrite(bytes: &[u8], name: &str, f: impl Fn(&str) -> String) -> Vec<u8> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..zip.len() {
        let mut e = zip.by_index(i).expect("entry");
        let n = e.name().to_string();
        let mut d = vec![];
        e.read_to_end(&mut d).expect("read");
        if n == name {
            d = f(&String::from_utf8(d).expect("utf8")).into_bytes();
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

const HANDOUT: &str = "ppt/handoutMasters/handoutMaster1.xml";

fn deck_with_handout() -> Vec<u8> {
    let mut p = defaults::new_presentation(None);
    p.handout_master = Some(Arc::new(Master { name: "Handout Master".into(), ..Default::default() }));
    deckcraft_pptx::export(&p).expect("export")
}

#[test]
fn true_false_spellings_and_handout_master() {
    let src = rewrite(&deck_with_handout(), HANDOUT, |xml| {
        let at = xml.find("</p:handoutMaster>").expect("end");
        format!("{}<p:hf sldNum=\"false\" dt=\"true\"/>{}", &xml[..at], &xml[at..])
    });
    let p = deckcraft_pptx::import(&src).expect("import");
    let hf = p.handout_master.as_ref().and_then(|m| m.header_footer);
    assert_eq!(hf, Some(HeaderFooterFlags { slide_number: Some(false), date: Some(true), ..Default::default() }));
    let flags = hf.unwrap_or_default();
    assert!(!flags.shows_slide_number() && flags.shows_header() && flags.shows_footer() && flags.shows_date());

    let xml = part(&deckcraft_pptx::export(&p).expect("export"), HANDOUT);
    let hf_at = xml.find(r#"<p:hf sldNum="0" dt="1"/>"#).unwrap_or_else(|| panic!("{xml}"));
    assert!(xml.find("<p:clrMap").expect("clrMap") < hf_at, "hf follows clrMap: {xml}");
}

#[test]
fn handout_master_without_flags_writes_none() {
    let p = deckcraft_pptx::import(&deck_with_handout()).expect("import");
    assert!(p.handout_master.as_ref().is_some_and(|m| m.header_footer.is_none()));
    assert!(!part(&deckcraft_pptx::export(&p).expect("export"), HANDOUT).contains("<p:hf"));
}
