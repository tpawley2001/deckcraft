//! A run's underline line (`a:uLn`) and the explicit "follow text" choices for its line and colour
//! (`a:uLnTx`, `a:uFillTx`) survive saving (ECMA-376 Part 1 §21.1.2.3.12-15).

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

fn shapes_xml() -> String {
    let runs = concat!(
        r#"<a:r><a:rPr lang="en-US" u="sng" dirty="0"><a:uLn w="38100"><a:solidFill><a:srgbClr val="00B050"/></a:solidFill><a:prstDash val="dash"/></a:uLn><a:uFill><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill></a:uFill></a:rPr><a:t>Own line</a:t></a:r>"#,
        r#"<a:r><a:rPr lang="en-US" u="sng" dirty="0"><a:uLnTx/><a:uFillTx/></a:rPr><a:t>Follows</a:t></a:r>"#,
    );
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="10" name="Under"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="914400" y="914400"/><a:ext cx="4572000" cy="914400"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr><p:txBody><a:bodyPr/><a:lstStyle/><a:p>{runs}</a:p></p:txBody></p:sp></p:spTree>"#
    )
}

fn source() -> Vec<u8> {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let slide = defaults::new_slide(&mut p, layout).expect("slide");
    p.slides.push(Arc::new(slide));
    let mut list = entries(&deckcraft_pptx::export(&p).expect("export"));
    let mut done = false;
    for (n, d) in list.iter_mut() {
        if n == "ppt/slides/slide1.xml" {
            let s = String::from_utf8(d.clone()).unwrap();
            assert!(s.contains("</p:spTree>"));
            *d = s.replacen("</p:spTree>", &shapes_xml(), 1).into_bytes();
            done = true;
        }
    }
    assert!(done, "no slide1.xml");
    pack(&list)
}

fn slide1(bytes: &[u8]) -> String {
    let (_, d) = entries(bytes).into_iter().find(|(n, _)| n == "ppt/slides/slide1.xml").expect("slide1");
    String::from_utf8(d).unwrap()
}

/// The XML of the element starting at `<tag` whose text contains `name="..."`.
fn element<'a>(xml: &'a str, tag: &str, name: &str) -> &'a str {
    let close = format!("</{tag}>");
    let mut from = 0;
    while let Some(i) = xml[from..].find(&format!("<{tag}>")).map(|i| i + from) {
        let end = xml[i..].find(&close).map(|e| i + e + close.len()).expect("closed");
        let el = &xml[i..end];
        if el.contains(&format!(r#"name="{name}""#)) {
            return el;
        }
        from = end;
    }
    panic!("no {tag} named {name} in {xml}");
}

/// The `a:rPr` of the run whose text is `text`.
fn rpr<'a>(el: &'a str, text: &str) -> &'a str {
    let t = el.find(&format!("<a:t>{text}</a:t>")).expect("run text");
    let i = el[..t].rfind("<a:rPr").expect("rPr");
    &el[i..t]
}

fn saved() -> String {
    let p = deckcraft_pptx::import(&source()).expect("import");
    let once = deckcraft_pptx::export(&p).expect("export");
    let twice = deckcraft_pptx::export(&deckcraft_pptx::import(&once).expect("reopen")).expect("export again");
    element(&slide1(&twice), "p:sp", "Under").to_string()
}

#[test]
fn own_underline_line_is_kept() {
    let sp = saved();
    let r = rpr(&sp, "Own line");
    let uln = &r[r.find("<a:uLn ").expect("uLn")..r.find("</a:uLn>").expect("uLn closed")];
    assert!(uln.contains(r#"w="38100""#) && uln.contains(r#"val="00B050""#) && uln.contains(r#"<a:prstDash val="dash"/>"#), "{uln}");
    assert!(r.contains(r#"<a:uFill><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill></a:uFill>"#), "{r}");
    // Schema order: uLn before uFill.
    assert!(r.find("<a:uLn").unwrap() < r.find("<a:uFill>").unwrap(), "{r}");
    assert_eq!(r.matches("<a:uLn ").count(), 1, "{r}");
}

#[test]
fn follow_text_choices_are_kept() {
    let sp = saved();
    let r = rpr(&sp, "Follows");
    assert!(r.contains("<a:uLnTx/>"), "{r}");
    assert!(r.contains("<a:uFillTx/>"), "{r}");
    assert!(r.find("<a:uLnTx/>").unwrap() < r.find("<a:uFillTx/>").unwrap(), "{r}");
    assert!(!r.contains("<a:uFill>") && !r.contains("<a:uLn "), "{r}");
}
