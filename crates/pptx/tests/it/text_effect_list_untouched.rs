//! Opening and saving a deck whose runs carry no effect list adds none: an empty `a:effectLst` in
//! an `a:rPr` means "no effects here" (ECMA-376 Part 1 §20.1.8.26), so it is written only for runs
//! that switch an inherited effect off.

use std::io::{Cursor, Read};

use deckcraft_engine::Session;

fn slide_parts(bytes: &[u8]) -> Vec<String> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let names: Vec<String> = zip.file_names().filter(|n| n.starts_with("ppt/slides/slide") && n.ends_with(".xml")).map(str::to_string).collect();
    names
        .iter()
        .map(|n| {
            let mut x = String::new();
            zip.by_name(n).expect("part").read_to_string(&mut x).expect("read");
            x
        })
        .collect()
}

/// The number of `a:rPr` elements in `xml` holding an empty effect list.
fn empty_run_effect_lists(xml: &str) -> usize {
    xml.split("<a:rPr")
        .skip(1)
        .filter(|tail| {
            let open_end = tail.find('>').unwrap_or(0);
            if tail[..open_end].ends_with('/') {
                return false;
            }
            let body = tail.find("</a:rPr>").map_or(*tail, |e| &tail[..e]);
            body.contains("<a:effectLst/>") || body.contains("<a:effectLst></a:effectLst>")
        })
        .count()
}

#[test]
fn reopening_and_saving_adds_no_empty_run_effect_list() {
    let mut s = Session::new();
    deckcraft_engine::sample::open_sample(&mut s).expect("sample");
    let first = deckcraft_pptx::export(&s.doc().expect("doc").doc).expect("export");
    let before: usize = slide_parts(&first).iter().map(|x| empty_run_effect_lists(x)).sum();
    assert_eq!(before, 0, "the fixture has no run effect lists to start with");
    let reopened = deckcraft_pptx::import(&first).expect("import");
    let again = deckcraft_pptx::export(&reopened).expect("export again");
    let parts = slide_parts(&again);
    assert!(parts.iter().any(|x| x.contains("<a:rPr")), "the slides have runs with props");
    assert!(parts.iter().all(|x| empty_run_effect_lists(x) == 0), "no empty effect list added to a run");
}
