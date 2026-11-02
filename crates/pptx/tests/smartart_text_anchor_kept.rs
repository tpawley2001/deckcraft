//! A SmartArt drawing shape's text keeps its vertical anchor when the deck is saved again
//! (ECMA-376 Part 1 §21.1.2.1.1 bodyPr `anchor`, ST_TextAnchoringType §20.1.10.59; an absent
//! `anchor` means top). PowerPoint's SmartArt shapes say `anchor="ctr"`; it must not turn into
//! "no anchor" (= top) in the written `dsp:txBody`.
//!
//! The deck is built here: an export of a new presentation with a SmartArt frame, data part and
//! drawing part written by the test.

use std::io::{Cursor, Read, Write};

use deckcraft_model::text::Anchor;
use deckcraft_model::{Presentation, Shape, ShapeKind, defaults};

const EMU: f64 = 12_700.0;

fn emu(pt: f64) -> i64 {
    (pt * EMU).round() as i64
}

/// One `dsp:sp` at (x, y), 144 × 72 pt, its text rectangle the shape's box; `anchor` is the
/// bodyPr attribute as written (None: no attribute).
fn drawing_shape(x: f64, y: f64, anchor: Option<&str>, text: &str) -> String {
    let xf = |tag: &str| format!(r#"<{tag}><a:off x="{}" y="{}"/><a:ext cx="{}" cy="{}"/></{tag}>"#, emu(x), emu(y), emu(144.0), emu(72.0));
    let anchor = anchor.map(|a| format!(r#" anchor="{a}""#)).unwrap_or_default();
    format!(
        r#"<dsp:sp modelId="{{00000000-0000-0000-0000-000000000000}}"><dsp:nvSpPr><dsp:cNvPr id="0" name=""/><dsp:cNvSpPr/></dsp:nvSpPr><dsp:spPr>{}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="1F4E79"/></a:solidFill></dsp:spPr><dsp:style><a:lnRef idx="0"><a:schemeClr val="accent1"/></a:lnRef><a:fillRef idx="1"><a:schemeClr val="accent1"/></a:fillRef><a:effectRef idx="0"><a:schemeClr val="accent1"/></a:effectRef><a:fontRef idx="minor"><a:schemeClr val="lt1"/></a:fontRef></dsp:style><dsp:txBody><a:bodyPr vert="horz" wrap="square" lIns="7620" tIns="7620" rIns="7620" bIns="7620" numCol="1" spcCol="1270"{anchor} anchorCtr="0"><a:noAutofit/></a:bodyPr><a:lstStyle/><a:p><a:pPr algn="ctr"/><a:r><a:rPr lang="en-US" sz="2000"/><a:t>{text}</a:t></a:r></a:p></dsp:txBody>{}</dsp:sp>"#,
        xf("a:xfrm"),
        xf("dsp:txXfrm"),
    )
}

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

/// A deck whose first slide holds a 432 × 288 pt SmartArt frame drawn by `shapes`.
fn smartart_deck(shapes: &[String]) -> Vec<u8> {
    let mut files = entries(&deckcraft_pptx::export(&defaults::new_presentation(None)).expect("export"));
    let frame = format!(
        r#"<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="90" name="Diagram 1"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr><p:xfrm><a:off x="{}" y="{}"/><a:ext cx="{}" cy="{}"/></p:xfrm><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/diagram"><dgm:relIds xmlns:dgm="http://schemas.openxmlformats.org/drawingml/2006/diagram" r:dm="rIdDm" r:lo="rIdLo" r:qs="rIdQs" r:cs="rIdCs"/></a:graphicData></a:graphic></p:graphicFrame></p:spTree>"#,
        emu(72.0),
        emu(72.0),
        emu(432.0),
        emu(288.0)
    );
    replace(&mut files, "ppt/slides/slide1.xml", "</p:spTree>", &frame);
    replace(
        &mut files,
        "ppt/slides/_rels/slide1.xml.rels",
        "</Relationships>",
        r#"<Relationship Id="rIdDm" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/diagramData" Target="../diagrams/data1.xml"/><Relationship Id="rIdDr" Type="http://schemas.microsoft.com/office/2007/relationships/diagramDrawing" Target="../diagrams/drawing1.xml"/></Relationships>"#,
    );
    // One outline node per drawn shape, so the frame reads as a SmartArt graphic (not a plain group).
    let node = |k: usize| format!("{{A0000000-0000-0000-0000-{k:012}}}");
    let nodes: String = (1..=shapes.len())
        .map(|k| format!(r#"<dgm:pt modelId="{}"><dgm:prSet phldrT="[Text]"/><dgm:spPr/><dgm:t><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US"/><a:t>Node {k}</a:t></a:r></a:p></dgm:t></dgm:pt>"#, node(k)))
        .collect();
    let cxns: String = (1..=shapes.len())
        .map(|k| format!(r#"<dgm:cxn modelId="{{C0000000-0000-0000-0000-{k:012}}}" srcId="{{D0C00000-0000-0000-0000-000000000000}}" destId="{}" srcOrd="{}" destOrd="0"/>"#, node(k), k - 1))
        .collect();
    let data = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<dgm:dataModel xmlns:dgm="http://schemas.openxmlformats.org/drawingml/2006/diagram" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><dgm:ptLst><dgm:pt modelId="{D0C00000-0000-0000-0000-000000000000}" type="doc"><dgm:prSet loTypeId="urn:microsoft.com/office/officeart/2005/8/layout/default"/><dgm:spPr/><dgm:t><a:bodyPr/><a:lstStyle/><a:p/></dgm:t></dgm:pt>{NODES}</dgm:ptLst><dgm:cxnLst>{CXNS}</dgm:cxnLst><dgm:extLst><a:ext uri="http://schemas.microsoft.com/office/drawing/2008/diagram"><dsp:dataModelExt xmlns:dsp="http://schemas.microsoft.com/office/drawing/2008/diagram" relId="rIdDr" minVer="http://schemas.openxmlformats.org/drawingml/2006/diagram"/></a:ext></dgm:extLst></dgm:dataModel>"#
        .replace("{NODES}", &nodes)
        .replace("{CXNS}", &cxns);
    let drawing = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<dsp:drawing xmlns:dgm="http://schemas.openxmlformats.org/drawingml/2006/diagram" xmlns:dsp="http://schemas.microsoft.com/office/drawing/2008/diagram" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><dsp:spTree><dsp:nvGrpSpPr><dsp:cNvPr id="0" name=""/><dsp:cNvGrpSpPr/></dsp:nvGrpSpPr><dsp:grpSpPr/>{}</dsp:spTree></dsp:drawing>"#,
        shapes.concat()
    );
    files.push(("ppt/diagrams/data1.xml".into(), data.as_bytes().to_vec()));
    files.push(("ppt/diagrams/drawing1.xml".into(), drawing.into_bytes()));
    zip_of(&files)
}

fn deck() -> Vec<u8> {
    smartart_deck(&[
        drawing_shape(0.0, 0.0, Some("ctr"), "Mid"),
        drawing_shape(216.0, 0.0, Some("b"), "Bot"),
        drawing_shape(0.0, 144.0, Some("t"), "Top"),
        drawing_shape(216.0, 144.0, None, "None"),
    ])
}

/// Every shape with text under `shapes`, groups included.
fn texts<'a>(shapes: &'a [Shape], out: &mut Vec<&'a Shape>) {
    for s in shapes {
        if let ShapeKind::Group { children, .. } = &s.kind {
            texts(children, out);
        }
        if s.text.as_ref().is_some_and(|t| !t.is_empty()) {
            out.push(s);
        }
    }
}

/// The model anchor of the text `text` on slide 1.
fn anchor_of(p: &Presentation, text: &str) -> Option<Anchor> {
    let mut all = vec![];
    texts(&p.slides[0].shapes, &mut all);
    let s = all.iter().find(|s| s.text.as_ref().is_some_and(|t| t.text() == text)).unwrap_or_else(|| panic!("no text {text:?}"));
    s.text.as_ref().expect("text").body.anchor
}

/// The `anchor` attribute of the `dsp:sp` bodyPr holding `text` in the written diagram drawing.
fn written_anchor(bytes: &[u8], text: &str) -> Option<String> {
    let files = entries(bytes);
    let drawing = files
        .iter()
        .filter(|(n, _)| n.starts_with("ppt/diagrams/"))
        .map(|(_, d)| String::from_utf8_lossy(d).into_owned())
        .find(|s| s.contains("<dsp:drawing") && s.contains(&format!("<a:t>{text}</a:t>")))
        .unwrap_or_else(|| panic!("no written diagram drawing holds {text:?}"));
    let at = drawing.find(&format!("<a:t>{text}</a:t>")).expect("text");
    let sp = drawing[..at].rfind("<dsp:sp ").or_else(|| drawing[..at].rfind("<dsp:sp>")).expect("dsp:sp");
    let body = &drawing[sp..at];
    let bp = body.find("<a:bodyPr").expect("bodyPr");
    let end = bp + body[bp..].find('>').expect("bodyPr end");
    let tag = &body[bp..end];
    let k = tag.find(" anchor=\"")?;
    let v = &tag[k + 9..];
    Some(v[..v.find('"').expect("quote")].to_string())
}

#[test]
fn smartart_middle_anchor_is_written_as_ctr() {
    let p = deckcraft_pptx::import(&deck()).expect("import");
    let out = deckcraft_pptx::export(&p).expect("export");
    assert_eq!(written_anchor(&out, "Mid").as_deref(), Some("ctr"));
}

#[test]
fn smartart_explicit_anchors_are_written_unchanged() {
    let p = deckcraft_pptx::import(&deck()).expect("import");
    let out = deckcraft_pptx::export(&p).expect("export");
    assert_eq!(written_anchor(&out, "Bot").as_deref(), Some("b"));
    for top in ["Top", "None"] {
        let a = written_anchor(&out, top);
        assert!(a.is_none() || a.as_deref() == Some("t"), "{top}: written anchor {a:?}, want top (t or absent)");
    }
}

#[test]
fn smartart_text_anchor_survives_a_round_trip() {
    let first = deckcraft_pptx::import(&deck()).expect("import");
    let again = deckcraft_pptx::import(&deckcraft_pptx::export(&first).expect("export")).expect("re-import");
    for text in ["Mid", "Bot", "Top", "None"] {
        assert_eq!(anchor_of(&again, text), anchor_of(&first, text), "{text}: anchor changed by a save");
    }
}
