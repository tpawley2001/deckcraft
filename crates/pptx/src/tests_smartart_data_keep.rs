//! An unedited SmartArt graphic's own data part is written back with its relationships: a
//! slide-jump hyperlink follows its slide when slides are renumbered, a node picture fill keeps its
//! picture part, and a data part over the diagram budget is generated from the outline instead.

use std::io::{Cursor, Read, Write};

use deckcraft_model::{Presentation, defaults};

fn entries(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    (0..z.len())
        .map(|i| {
            let mut f = z.by_index(i).unwrap();
            let mut d = vec![];
            f.read_to_end(&mut d).unwrap();
            (f.name().to_string(), d)
        })
        .collect()
}

fn zip_of(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (n, d) in files {
        z.start_file(n.as_str(), zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(d).unwrap();
    }
    z.finish().unwrap().into_inner()
}

fn part(files: &[(String, Vec<u8>)], name: &str) -> Option<String> {
    files.iter().find(|(n, _)| n == name).map(|(_, d)| String::from_utf8(d.clone()).unwrap())
}

fn replace(files: &mut [(String, Vec<u8>)], name: &str, from: &str, to: &str) {
    let (_, d) = files.iter_mut().find(|(n, _)| n == name).unwrap();
    let s = String::from_utf8(d.clone()).unwrap();
    assert!(s.contains(from), "{name} has no {from}");
    *d = s.replacen(from, to, 1).into_bytes();
}

/// A deck of `slides` slides whose slide 1 holds a one-node SmartArt; the node point's `dgm:spPr`
/// and run properties are `sp_pr` and `r_pr`, `extra` is added to the data part and `rels` are the
/// data part's relationships.
fn deck(slides: usize, sp_pr: &str, r_pr: &str, extra: &str, rels: &str, more: Vec<(String, Vec<u8>)>) -> Vec<u8> {
    let mut p = defaults::new_presentation(None);
    for _ in 1..slides {
        let layout = p.slides[0].layout;
        let s = defaults::new_slide(&mut p, layout).unwrap();
        p.slides.push(std::sync::Arc::new(s));
    }
    let mut files = entries(&crate::export(&p).unwrap());
    let frame = r#"<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="90" name="Diagram 1"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr><p:xfrm><a:off x="914400" y="914400"/><a:ext cx="5486400" cy="3657600"/></p:xfrm><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/diagram"><dgm:relIds xmlns:dgm="http://schemas.openxmlformats.org/drawingml/2006/diagram" r:dm="rIdDm" r:lo="rIdLo" r:qs="rIdQs" r:cs="rIdCs"/></a:graphicData></a:graphic></p:graphicFrame></p:spTree>"#;
    replace(&mut files, "ppt/slides/slide1.xml", "</p:spTree>", frame);
    replace(
        &mut files,
        "ppt/slides/_rels/slide1.xml.rels",
        "</Relationships>",
        r#"<Relationship Id="rIdDm" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/diagramData" Target="../diagrams/data1.xml"/><Relationship Id="rIdDr" Type="http://schemas.microsoft.com/office/2007/relationships/diagramDrawing" Target="../diagrams/drawing1.xml"/></Relationships>"#,
    );
    let data = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<dgm:dataModel xmlns:dgm="http://schemas.openxmlformats.org/drawingml/2006/diagram" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><dgm:ptLst><dgm:pt modelId="D" type="doc"><dgm:prSet loTypeId="urn:microsoft.com/office/officeart/2005/8/layout/default" loCatId="list"/><dgm:spPr/><dgm:t><a:bodyPr/><a:p><a:endParaRPr/></a:p></dgm:t></dgm:pt><dgm:pt modelId="A"><dgm:prSet custT="1"/><dgm:spPr>{sp_pr}</dgm:spPr><dgm:t><a:bodyPr/><a:p><a:r><a:rPr lang="en-US">{r_pr}</a:rPr><a:t>Alpha</a:t></a:r></a:p></dgm:t></dgm:pt></dgm:ptLst><dgm:cxnLst><dgm:cxn modelId="C" srcId="D" destId="A" srcOrd="0" destOrd="0"/></dgm:cxnLst><dgm:bg/><dgm:whole/>{extra}</dgm:dataModel>"#
    );
    files.push(("ppt/diagrams/data1.xml".into(), data.into_bytes()));
    files.push((
        "ppt/diagrams/_rels/data1.xml.rels".into(),
        format!(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{rels}</Relationships>"#).into_bytes(),
    ));
    let drawing = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<dsp:drawing xmlns:dsp="http://schemas.microsoft.com/office/drawing/2008/diagram" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><dsp:spTree><dsp:nvGrpSpPr><dsp:cNvPr id="0" name=""/><dsp:cNvGrpSpPr/></dsp:nvGrpSpPr><dsp:grpSpPr/><dsp:sp modelId="S"><dsp:nvSpPr><dsp:cNvPr id="0" name=""/><dsp:cNvSpPr/></dsp:nvSpPr><dsp:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="2000000" cy="1000000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></dsp:spPr><dsp:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US"/><a:t>Alpha</a:t></a:r></a:p></dsp:txBody></dsp:sp></dsp:spTree></dsp:drawing>"#;
    files.push(("ppt/diagrams/drawing1.xml".into(), drawing.as_bytes().to_vec()));
    files.extend(more);
    zip_of(&files)
}

/// The saved deck's data part of slide 1's diagram, that part's rels, and every entry.
fn saved(p: &Presentation) -> (String, String, Vec<(String, Vec<u8>)>) {
    let files = entries(&crate::export(p).unwrap());
    let rels = part(&files, "ppt/slides/_rels/slide1.xml.rels").unwrap();
    let doc = crate::xml::parse(rels.as_bytes()).unwrap();
    let rel = doc.root.children_named("Relationship").find(|r| r.attr("Type").is_some_and(|t| t.ends_with("/diagramData"))).unwrap();
    let name = format!("ppt/{}", rel.attr("Target").unwrap().trim_start_matches("../"));
    let (dir, file) = name.rsplit_once('/').unwrap();
    let data_rels = part(&files, &format!("{dir}/_rels/{file}.rels")).unwrap_or_default();
    (part(&files, &name).unwrap(), data_rels, files)
}

/// The target of relationship `id` in a rels part.
fn target(rels: &str, id: &str) -> String {
    let doc = crate::xml::parse(rels.as_bytes()).unwrap();
    let rel = doc.root.children_named("Relationship").find(|r| r.attr("Id") == Some(id)).unwrap_or_else(|| panic!("no {id}: {rels}"));
    rel.attr("Target").unwrap().to_string()
}

#[test]
fn slide_jump_in_the_kept_data_part_follows_its_slide() {
    let rels =
        r#"<Relationship Id="rIdS" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide" Target="../slides/slide3.xml"/>"#;
    let link = r#"<a:hlinkClick r:id="rIdS" action="ppaction://hlinksldjump"/>"#;
    let mut p = crate::import(&deck(3, "", link, "", rels, vec![])).unwrap();
    p.slides.remove(1);
    let (data, data_rels, files) = saved(&p);
    assert!(data.contains("custT=\"1\"") && data.contains("rIdS"), "the file's data part is kept: {data}");
    // The old third slide is now the second: the link names its new part.
    let t = target(&data_rels, "rIdS");
    let pres_rels = part(&files, "ppt/_rels/presentation.xml.rels").unwrap();
    let pres = part(&files, "ppt/presentation.xml").unwrap();
    let doc = crate::xml::parse(pres.as_bytes()).unwrap();
    let second = doc.root.child("sldIdLst").and_then(|l| l.children_named("sldId").nth(1)).and_then(|s| s.attr("r:id")).unwrap().to_string();
    assert_eq!(format!("../{}", target(&pres_rels, &second)), t, "rIdS points at the second slide's part");
}

#[test]
fn a_slide_jump_to_a_removed_slide_regenerates_the_data_part() {
    let rels =
        r#"<Relationship Id="rIdS" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide" Target="../slides/slide2.xml"/>"#;
    let link = r#"<a:hlinkClick r:id="rIdS" action="ppaction://hlinksldjump"/>"#;
    let mut p = crate::import(&deck(2, "", link, "", rels, vec![])).unwrap();
    p.slides.remove(1);
    let (data, data_rels, _) = saved(&p);
    assert!(!data.contains("rIdS") && !data_rels.contains("rIdS"), "no relationship to a slide that is gone: {data} {data_rels}");
    assert!(data.contains(">Alpha<"), "the outline is still written: {data}");
}

#[test]
fn node_picture_fill_in_the_kept_data_part_keeps_its_picture() {
    let png: Vec<u8> = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x01\0\0\0\x01\x08\x06\0\0\0\x1f\x15\xc4\x89\0\0\0\rIDATx\x9cc\xf8\x0f\x04\0\x09\xfb\x03\xfd\xe3U\xf2\x9c\0\0\0\0IEND\xaeB`\x82".to_vec();
    let rels = r#"<Relationship Id="rIdImg" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="../media/image77.png"/>"#;
    let fill = r#"<a:blipFill><a:blip r:embed="rIdImg"/><a:stretch><a:fillRect/></a:stretch></a:blipFill>"#;
    let p = crate::import(&deck(1, fill, "", "", rels, vec![("ppt/media/image77.png".into(), png.clone())])).unwrap();
    let (data, data_rels, files) = saved(&p);
    assert!(data.contains("r:embed=\"rIdImg\""), "the node's picture fill is kept: {data}");
    let t = target(&data_rels, "rIdImg");
    let name = format!("ppt/{}", t.trim_start_matches("../"));
    let bytes = files.iter().find(|(n, _)| *n == name).map(|(_, d)| d.clone()).unwrap_or_else(|| panic!("{name} is written"));
    assert_eq!(bytes, png, "the picture part holds the node's picture");
}

#[test]
fn a_data_part_over_the_budget_is_generated_from_the_outline() {
    let pad = format!("<!--{}-->", " ".repeat(5 << 20));
    let p = crate::import(&deck(1, "", "", &pad, "", vec![])).unwrap();
    let d = p.slides[0].shapes.iter().find_map(|s| s.diagram.as_ref()).expect("modelled diagram");
    assert!(d.data_xml.is_none(), "an over-budget data part isn't kept");
    let (data, _, _) = saved(&p);
    assert!(data.contains(">Alpha<") && !data.contains("custT"), "the data part is generated: {}", data.len());
}

#[test]
fn drawing_rel_is_set_in_the_data_model_extension() {
    let ext =
        |a: &str| format!(r#"<dgm:dataModel><dgm:extLst><a:ext uri="u"><dsp:dataModelExt xmlns:dsp="x" {a}/></a:ext></dgm:extLst></dgm:dataModel>"#);
    assert_eq!(crate::dgm::with_drawing_rel(&ext(r#"relId="rIdOld" minVer="m""#), "rId9"), ext(r#"relId="rId9" minVer="m""#));
    assert_eq!(crate::dgm::with_drawing_rel(&ext("relId = 'old'"), "rId9"), ext("relId = 'rId9'"));
    assert!(crate::dgm::with_drawing_rel(&ext(r#"minVer="m""#), "rId9").contains(r#"minVer="m" relId="rId9"/>"#));
    assert_eq!(crate::dgm::with_drawing_rel("<dgm:dataModel/>", "rId9"), "<dgm:dataModel/>");
}
