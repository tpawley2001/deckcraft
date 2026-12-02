//! A tag list as PowerPoint accepts it (ECMA-376 Part 1 §19.3.3.1 `p:tag`; [MS-OI29500] 2.1.1135:
//! every tag has a name, and names are unique within a list ignoring case). Saving keeps the first
//! of equal names and leaves out tags with an empty name; the model is not changed.

use std::io::{Cursor, Read};
use std::sync::Arc;

use deckcraft_model::{LayoutType, defaults};

fn tags(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter().map(|(n, v)| (n.to_string(), v.to_string())).collect()
}

/// The `name=val` pairs of every `p:tag` in the deck's tags parts, in part order.
fn written(list: &[(&str, &str)]) -> Vec<String> {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let mut slide = defaults::new_slide(&mut p, layout).expect("slide");
    slide.tags = tags(list);
    p.slides.push(Arc::new(slide));
    let bytes = deckcraft_pptx::export(&p).expect("export");
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut names: Vec<String> = zip.file_names().filter(|n| n.starts_with("ppt/tags/")).map(str::to_string).collect();
    names.sort();
    let mut out = vec![];
    for n in names {
        let mut xml = String::new();
        zip.by_name(&n).expect("tags part").read_to_string(&mut xml).expect("read");
        for el in xml.split("<p:tag ").skip(1) {
            let attr = |a: &str| {
                let k = format!("{a}=\"");
                let i = el.find(&k).map(|i| i + k.len())?;
                Some(el[i..i + el[i..].find('"')?].to_string())
            };
            out.push(format!("{}={}", attr("name").expect("name attribute"), attr("val").expect("val attribute")));
        }
    }
    out
}

#[test]
fn case_insensitive_duplicates_keep_the_first() {
    assert_eq!(written(&[("A", "1"), ("a", "2"), ("B", "3")]), ["A=1", "B=3"]);
}

#[test]
fn empty_names_are_left_out() {
    assert_eq!(written(&[("", "x"), ("C", "4")]), ["C=4"]);
}

#[test]
fn timing_tag_duplicates_keep_the_first() {
    assert_eq!(written(&[("TIMING", "|1.0"), ("timing", "|2.0")]), ["TIMING=|1.0"]);
}

#[test]
fn empty_values_are_written_and_count_as_the_first() {
    assert_eq!(written(&[("K", ""), ("k", "z")]), ["K="]);
}

#[test]
fn distinct_tags_are_unchanged() {
    assert_eq!(written(&[("X", "1"), ("Y", "2")]), ["X=1", "Y=2"]);
}
