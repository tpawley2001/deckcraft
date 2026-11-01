//! A shape's own extension list in its shape properties (`a:spPr/a:extLst`, ECMA-376 Part 1
//! §20.1.2.2.35) is kept: PowerPoint stores there the fill, line and effects it remembers for a shape
//! set to No fill / No line (`a14:hiddenFill`, `a14:hiddenLine`, `a14:hiddenEffects`).

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_model::{ColorRef, Fill, LayoutType, Rgba, defaults};

const A14: &str = "http://schemas.microsoft.com/office/drawing/2010/main";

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

fn ext(uri: &str, body: &str) -> String {
    format!(r#"<a:ext uri="{uri}">{body}</a:ext>"#)
}

fn shapes_xml() -> String {
    let hidden_fill = ext(
        "{909E8E84-426E-40DD-AFC4-6F175D3DCCD1}",
        &format!(r#"<a14:hiddenFill xmlns:a14="{A14}"><a:solidFill><a:srgbClr val="4472C4"/></a:solidFill></a14:hiddenFill>"#),
    );
    let hidden_line = ext(
        "{91240B29-F687-4F45-9708-019B960494DF}",
        &format!(r#"<a14:hiddenLine xmlns:a14="{A14}" w="12700"><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill></a14:hiddenLine>"#),
    );
    let hidden_fx = ext(
        "{AF507438-7753-43E0-B8FC-AC1667EBCBE1}",
        &format!(
            r#"<a14:hiddenEffects xmlns:a14="{A14}"><a:effectDag><a:outerShdw blurRad="40000" dist="23000" dir="5400000" rotWithShape="0"><a:srgbClr val="000000"><a:alpha val="35000"/></a:srgbClr></a:outerShdw></a:effectDag></a14:hiddenEffects>"#
        ),
    );
    let other = ext("{12345678-0000-4000-8000-ABCDEFABCDEF}", r#"<x:thing xmlns:x="urn:example:vendor" v="7"/>"#);
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="10" name="Box"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="914400" y="914400"/><a:ext cx="1828800" cy="914400"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/><a:ln><a:noFill/></a:ln><a:extLst>{hidden_fill}{hidden_line}{hidden_fx}{other}</a:extLst></p:spPr></p:sp><p:cxnSp><p:nvCxnSpPr><p:cNvPr id="11" name="Link"/><p:cNvCxnSpPr/><p:nvPr/></p:nvCxnSpPr><p:spPr><a:xfrm><a:off x="914400" y="2743200"/><a:ext cx="1828800" cy="0"/></a:xfrm><a:prstGeom prst="line"><a:avLst/></a:prstGeom><a:ln><a:noFill/></a:ln><a:extLst>{hidden_line}</a:extLst></p:spPr></p:cxnSp></p:spTree>"#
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

fn sp_pr(el: &str) -> &str {
    let i = el.find("<p:spPr").expect("spPr");
    let j = el.find("</p:spPr>").expect("/spPr") + "</p:spPr>".len();
    &el[i..j]
}

#[test]
fn remembered_fill_line_and_effects_survive_saving() {
    let p = deckcraft_pptx::import(&source()).expect("import");
    let out = deckcraft_pptx::export(&p).expect("export");
    let xml = slide1(&out);
    let pr = sp_pr(element(&xml, "p:sp", "Box"));
    for want in [
        "a14:hiddenFill",
        r#"val="4472C4""#,
        "a14:hiddenLine",
        r#"w="12700""#,
        r#"val="FF0000""#,
        "a14:hiddenEffects",
        r#"blurRad="40000""#,
        "{909E8E84-426E-40DD-AFC4-6F175D3DCCD1}",
        "{91240B29-F687-4F45-9708-019B960494DF}",
        "{AF507438-7753-43E0-B8FC-AC1667EBCBE1}",
        A14,
    ] {
        assert!(pr.contains(want), "missing {want} in {pr}");
    }
    // The extension list is the last child of spPr, after the line.
    let ln = pr.find("<a:ln").expect("ln");
    let el = pr.find("<a:extLst>").expect("extLst");
    assert!(el > ln, "extLst before ln: {pr}");
    assert!(pr.trim_end().ends_with("</a:extLst></p:spPr>"), "extLst not last: {pr}");
}

#[test]
fn other_spsppr_extensions_are_kept_too() {
    let p = deckcraft_pptx::import(&source()).expect("import");
    let xml = slide1(&deckcraft_pptx::export(&p).expect("export"));
    let pr = sp_pr(element(&xml, "p:sp", "Box"));
    assert!(pr.contains("{12345678-0000-4000-8000-ABCDEFABCDEF}"), "{pr}");
    assert!(pr.contains(r#"xmlns:x="urn:example:vendor""#) && pr.contains(r#"v="7""#), "{pr}");
}

#[test]
fn connectors_keep_their_remembered_line() {
    let p = deckcraft_pptx::import(&source()).expect("import");
    let xml = slide1(&deckcraft_pptx::export(&p).expect("export"));
    let pr = sp_pr(element(&xml, "p:cxnSp", "Link"));
    assert!(pr.contains("a14:hiddenLine") && pr.contains(r#"val="FF0000""#), "{pr}");
}

#[test]
fn saving_twice_does_not_duplicate() {
    let p = deckcraft_pptx::import(&source()).expect("import");
    let once = deckcraft_pptx::export(&p).expect("export");
    let twice = deckcraft_pptx::export(&deckcraft_pptx::import(&once).expect("reopen")).expect("export again");
    let xml = slide1(&twice);
    let pr = sp_pr(element(&xml, "p:sp", "Box"));
    assert_eq!(pr.matches("<a14:hiddenFill").count(), 1, "{pr}");
    assert_eq!(pr.matches("<a14:hiddenLine").count(), 1, "{pr}");
    assert_eq!(pr.matches("<a:extLst>").count(), 1, "{pr}");
}

#[test]
fn giving_the_shape_a_fill_forgets_the_remembered_fill_only() {
    let mut p = deckcraft_pptx::import(&source()).expect("import");
    let mut slide = (*p.slides[0]).clone();
    let sh = slide.shapes.iter_mut().find(|s| s.name == "Box").expect("Box");
    assert_eq!(sh.fill, Some(Fill::None));
    sh.fill = Some(Fill::solid(ColorRef::rgb(Rgba::rgb(0, 176, 80))));
    p.slides[0] = Arc::new(slide);
    let xml = slide1(&deckcraft_pptx::export(&p).expect("export"));
    let pr = sp_pr(element(&xml, "p:sp", "Box"));
    assert!(pr.contains(r#"val="00B050""#), "{pr}");
    assert!(!pr.contains("hiddenFill"), "remembered fill kept on a filled shape: {pr}");
    assert!(pr.contains("a14:hiddenLine"), "remembered line lost: {pr}");
    assert!(pr.contains("a14:hiddenEffects"), "remembered effects lost: {pr}");
}
