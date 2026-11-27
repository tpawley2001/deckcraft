//! An imported SmartArt graphic whose outline is not edited keeps its data part's own content on
//! save: node text formatting (`a:rPr` size and colour, `custT`), node shape fills (`dgm:spPr`) and
//! node hyperlinks with their relationships. Editing the outline still regenerates the data part.
//!
//! The deck is built here: an export of a new presentation with a SmartArt frame, data part (with
//! its own relationships) and drawing part written by the test.

use std::io::{Cursor, Read, Write};

use deckcraft_model::{ShapeKind, defaults};

fn entries(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    (0..z.len())
        .map(|i| {
            let mut f = z.by_index(i).expect("entry");
            let mut d = vec![];
            f.read_to_end(&mut d).expect("read");
            (f.name().to_string(), d)
        })
        .collect()
}

fn zip_of(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let o = zip::write::SimpleFileOptions::default();
    for (n, d) in files {
        z.start_file(n.as_str(), o).expect("start");
        z.write_all(d).expect("write");
    }
    z.finish().expect("finish").into_inner()
}

fn replace(files: &mut [(String, Vec<u8>)], name: &str, from: &str, to: &str) {
    let (_, d) = files.iter_mut().find(|(n, _)| n == name).unwrap_or_else(|| panic!("{name} missing"));
    let s = String::from_utf8(d.clone()).expect("utf8");
    assert!(s.contains(from), "{name} has no {from}");
    *d = s.replacen(from, to, 1).into_bytes();
}

const NODE_A: &str = "{11111111-0000-0000-0000-000000000001}";
const NODE_B: &str = "{11111111-0000-0000-0000-000000000002}";
const DOC: &str = "{11111111-0000-0000-0000-000000000000}";
const URL: &str = "https://example.com/smartart-link";

/// A deck whose slide 1 holds a two-node list SmartArt. Node A's run is 24 pt red with an external
/// hyperlink (relationship `rIdH1` of the data part) and `custT="1"`; node B's shape has a green fill.
fn deck() -> Vec<u8> {
    let mut files = entries(&deckcraft_pptx::export(&defaults::new_presentation(None)).expect("export"));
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
<dgm:dataModel xmlns:dgm="http://schemas.openxmlformats.org/drawingml/2006/diagram" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><dgm:ptLst><dgm:pt modelId="{DOC}" type="doc"><dgm:prSet loTypeId="urn:microsoft.com/office/officeart/2005/8/layout/default" loCatId="list" qsTypeId="urn:microsoft.com/office/officeart/2005/8/quickstyle/simple1" qsCatId="simple" csTypeId="urn:microsoft.com/office/officeart/2005/8/colors/accent1_2" csCatId="accent1" phldr="1"/><dgm:spPr/><dgm:t><a:bodyPr/><a:lstStyle/><a:p><a:endParaRPr lang="en-US"/></a:p></dgm:t></dgm:pt><dgm:pt modelId="{NODE_A}"><dgm:prSet phldrT="[Text]" custT="1"/><dgm:spPr/><dgm:t><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US" sz="2400"><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill><a:hlinkClick r:id="rIdH1"/></a:rPr><a:t>Alpha</a:t></a:r></a:p></dgm:t></dgm:pt><dgm:pt modelId="{NODE_B}"><dgm:prSet phldrT="[Text]"/><dgm:spPr><a:solidFill><a:srgbClr val="00B050"/></a:solidFill></dgm:spPr><dgm:t><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US"/><a:t>Beta</a:t></a:r></a:p></dgm:t></dgm:pt></dgm:ptLst><dgm:cxnLst><dgm:cxn modelId="{{22222222-0000-0000-0000-000000000001}}" srcId="{DOC}" destId="{NODE_A}" srcOrd="0" destOrd="0"/><dgm:cxn modelId="{{22222222-0000-0000-0000-000000000002}}" srcId="{DOC}" destId="{NODE_B}" srcOrd="1" destOrd="0"/></dgm:cxnLst><dgm:bg/><dgm:whole/><dgm:extLst><a:ext uri="http://schemas.microsoft.com/office/drawing/2008/diagram"><dsp:dataModelExt xmlns:dsp="http://schemas.microsoft.com/office/drawing/2008/diagram" relId="rIdDr" minVer="http://schemas.openxmlformats.org/drawingml/2006/diagram"/></a:ext></dgm:extLst></dgm:dataModel>"#
    );
    let data_rels = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rIdH1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink" Target="{URL}" TargetMode="External"/></Relationships>"#
    );
    let drawing = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<dsp:drawing xmlns:dgm="http://schemas.openxmlformats.org/drawingml/2006/diagram" xmlns:dsp="http://schemas.microsoft.com/office/drawing/2008/diagram" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><dsp:spTree><dsp:nvGrpSpPr><dsp:cNvPr id="0" name=""/><dsp:cNvGrpSpPr/></dsp:nvGrpSpPr><dsp:grpSpPr/><dsp:sp modelId="{33333333-0000-0000-0000-000000000001}"><dsp:nvSpPr><dsp:cNvPr id="0" name=""/><dsp:cNvSpPr/></dsp:nvSpPr><dsp:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="2000000" cy="1000000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></dsp:spPr><dsp:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US" sz="2400"/><a:t>Alpha</a:t></a:r></a:p></dsp:txBody></dsp:sp><dsp:sp modelId="{33333333-0000-0000-0000-000000000002}"><dsp:nvSpPr><dsp:cNvPr id="0" name=""/><dsp:cNvSpPr/></dsp:nvSpPr><dsp:spPr><a:xfrm><a:off x="2400000" y="0"/><a:ext cx="2000000" cy="1000000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="00B050"/></a:solidFill></dsp:spPr><dsp:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US"/><a:t>Beta</a:t></a:r></a:p></dsp:txBody></dsp:sp></dsp:spTree></dsp:drawing>"#;
    files.push(("ppt/diagrams/data1.xml".into(), data.into_bytes()));
    files.push(("ppt/diagrams/_rels/data1.xml.rels".into(), data_rels.into_bytes()));
    files.push(("ppt/diagrams/drawing1.xml".into(), drawing.as_bytes().to_vec()));
    zip_of(&files)
}

fn part(files: &[(String, Vec<u8>)], name: &str) -> Option<String> {
    files.iter().find(|(n, _)| n == name).map(|(_, d)| String::from_utf8(d.clone()).expect("utf8"))
}

/// The saved deck's diagram data part (found through slide 1's `diagramData` relationship) and
/// that part's relationships XML (empty when it has none).
fn saved_data(bytes: &[u8]) -> (String, String, Vec<(String, Vec<u8>)>) {
    let files = entries(bytes);
    let rels = part(&files, "ppt/slides/_rels/slide1.xml.rels").expect("slide rels");
    let i = rels.find("relationships/diagramData\"").or_else(|| rels.find("relationships/diagramData'")).expect("diagramData rel");
    let rel_start = rels[..i].rfind("<Relationship ").expect("rel start");
    let rel = &rels[rel_start..rels[rel_start..].find("/>").map(|e| rel_start + e).expect("rel end")];
    let t = rel.find("Target=\"").expect("target") + 8;
    let target = &rel[t..t + rel[t..].find('"').expect("target end")];
    let name = format!("ppt/{}", target.trim_start_matches("../"));
    let data = part(&files, &name).unwrap_or_else(|| panic!("{name} missing"));
    let (dir, file) = name.rsplit_once('/').expect("dir");
    let data_rels = part(&files, &format!("{dir}/_rels/{file}.rels")).unwrap_or_default();
    (data, data_rels, files)
}

fn roundtrip() -> (String, String, Vec<(String, Vec<u8>)>) {
    let p = deckcraft_pptx::import(&deck()).expect("import");
    assert!(
        p.slides[0].shapes.iter().any(|s| matches!(s.kind, ShapeKind::Group { .. }) && s.diagram.is_some()),
        "the SmartArt frame is read as a modelled diagram"
    );
    saved_data(&deckcraft_pptx::export(&p).expect("export"))
}

#[test]
fn unedited_smartart_keeps_node_text_formatting() {
    let (data, _, _) = roundtrip();
    assert!(data.contains("custT=\"1\""), "node A's custom-text mark is kept: {data}");
    assert!(data.contains("sz=\"2400\""), "node A's 24 pt run size is kept: {data}");
    assert!(data.contains("FF0000"), "node A's red run colour is kept: {data}");
}

#[test]
fn unedited_smartart_keeps_node_shape_fill() {
    let (data, _, _) = roundtrip();
    assert!(data.contains("00B050"), "node B's green dgm:spPr fill is kept: {data}");
}

#[test]
fn unedited_smartart_keeps_node_hyperlink_and_its_relationship() {
    let (data, data_rels, _) = roundtrip();
    let i = data.find("hlinkClick").unwrap_or_else(|| panic!("node A's hyperlink is kept: {data}"));
    let tail = &data[i..];
    let r = tail.find("r:id=\"").expect("hlinkClick r:id") + 6;
    let rid = &tail[r..r + tail[r..].find('"').expect("rid end")];
    let rel = data_rels
        .split("<Relationship ")
        .find(|x| x.contains(&format!("Id=\"{rid}\"")))
        .unwrap_or_else(|| panic!("data part has relationship {rid}: {data_rels}"));
    assert!(rel.contains(URL) && rel.contains("TargetMode=\"External\""), "{rid} is the external link: {rel}");
}

#[test]
fn kept_data_part_points_at_the_saved_drawing() {
    let (data, _, files) = roundtrip();
    let i = data.find("dataModelExt").expect("dataModelExt kept");
    let r = data[i..].find("relId=\"").expect("relId") + i + 7;
    let rid = &data[r..r + data[r..].find('"').expect("relId end")];
    let rels = part(&files, "ppt/slides/_rels/slide1.xml.rels").expect("slide rels");
    let rel = rels
        .split("<Relationship ")
        .find(|x| x.contains(&format!("Id=\"{rid}\"")))
        .unwrap_or_else(|| panic!("slide 1 has relationship {rid}: {rels}"));
    assert!(rel.contains("diagramDrawing"), "dataModelExt relId names slide 1's diagramDrawing relationship: {rel}");
}

#[test]
fn edited_outline_still_regenerates_the_data_part() {
    let mut p = deckcraft_pptx::import(&deck()).expect("import");
    let d = std::sync::Arc::make_mut(&mut p.slides[0]).shapes.iter_mut().find_map(|s| s.diagram.as_mut()).expect("diagram");
    d.nodes[0].text = "Gamma".into();
    let (data, _, _) = saved_data(&deckcraft_pptx::export(&p).expect("export"));
    assert!(data.contains(">Gamma<"), "the edited node text is written: {data}");
    assert!(!data.contains(">Alpha<"), "the old node text is gone: {data}");
}
