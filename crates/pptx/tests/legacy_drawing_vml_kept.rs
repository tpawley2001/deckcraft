//! Legacy diagram frames (an Office 97 organization chart kept as `com:legacyDrawing spid`) keep the
//! slide's VML drawing part on save, so the spid always names a VML shape in the saved file.

use std::collections::HashMap;
use std::io::{Cursor, Read, Write};

use deckcraft_model::defaults;

const SPID: &str = "_x0000_s2056";

const FRAME: &str = r#"<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="90" name="Org chart"/><p:cNvGraphicFramePr><a:graphicFrameLocks/></p:cNvGraphicFramePr><p:nvPr/></p:nvGraphicFramePr><p:xfrm><a:off x="914400" y="914400"/><a:ext cx="3419475" cy="1709738"/></p:xfrm><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/compatibility"><com:legacyDrawing xmlns:com="http://schemas.openxmlformats.org/drawingml/2006/compatibility" spid="_x0000_s2056"/></a:graphicData></a:graphic></p:graphicFrame>"#;

const VML: &str = r##"<xml xmlns:v="urn:schemas-microsoft-com:vml" xmlns:o="urn:schemas-microsoft-com:office:office"><o:shapelayout v:ext="edit"><o:idmap v:ext="edit" data="2"/></o:shapelayout><v:group id="_x0000_s2056" editas="orgchart" style="position:absolute;left:72pt;top:72pt;width:269pt;height:135pt" coordorigin="0,0" coordsize="2690,1350"><v:rect id="_x0000_s2057" style="position:absolute;left:0;top:0;width:900;height:400"/><v:rect id="_s2058" o:spid="_x0000_s2058" style="position:absolute;left:1000;top:800;width:900;height:400"/></v:group></xml>"##;

const VML_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.microsoft.com/office/2006/relationships/legacyDiagramText" Target="legacyDiagramText1.bin"/></Relationships>"#;

const DIAGRAM_TEXT: &[u8] = b"legacy diagram text bytes \x00\x01\x02";

const VML_REL: &str = r#"<Relationship Id="rIdVml" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/vmlDrawing" Target="../drawings/vmlDrawing1.vml"/>"#;

const VML_TYPE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/vmlDrawing";
const TEXT_TYPE: &str = "http://schemas.microsoft.com/office/2006/relationships/legacyDiagramText";

/// A new deck whose first slide holds a legacy diagram frame; with `vml` the slide also has the VML
/// drawing (and its diagram-text part) that the frame's spid names.
fn deck(vml: bool) -> Vec<u8> {
    let bytes = deckcraft_pptx::export(&defaults::new_presentation(None)).expect("export");
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let o = zip::write::SimpleFileOptions::default();
    for i in 0..z.len() {
        let mut f = z.by_index(i).expect("entry");
        let mut d = vec![];
        f.read_to_end(&mut d).expect("read");
        let name = f.name().to_string();
        let s = || String::from_utf8(d.clone()).expect("utf8");
        if name == "ppt/slides/slide1.xml" {
            let s = s();
            let at = s.rfind("</p:spTree>").expect("spTree");
            d = format!("{}{FRAME}{}", &s[..at], &s[at..]).into_bytes();
        } else if name == "ppt/slides/_rels/slide1.xml.rels" && vml {
            d = s().replace("</Relationships>", &format!("{VML_REL}</Relationships>")).into_bytes();
        } else if name == "[Content_Types].xml" && vml {
            let extra = r#"<Default Extension="vml" ContentType="application/vnd.openxmlformats-officedocument.vmlDrawing"/><Override PartName="/ppt/drawings/legacyDiagramText1.bin" ContentType="application/vnd.ms-office.legacyDiagramText"/>"#;
            d = s().replace("</Types>", &format!("{extra}</Types>")).into_bytes();
        }
        out.start_file(name, o).expect("start");
        out.write_all(&d).expect("write");
    }
    if vml {
        for (name, data) in [
            ("ppt/drawings/vmlDrawing1.vml", VML.as_bytes()),
            ("ppt/drawings/_rels/vmlDrawing1.vml.rels", VML_RELS.as_bytes()),
            ("ppt/drawings/legacyDiagramText1.bin", DIAGRAM_TEXT),
        ] {
            out.start_file(name, o).expect("start");
            out.write_all(data).expect("write");
        }
    }
    out.finish().expect("finish").into_inner()
}

fn resave(bytes: &[u8]) -> Vec<u8> {
    deckcraft_pptx::export(&deckcraft_pptx::import(bytes).expect("import")).expect("export")
}

fn parts(bytes: &[u8]) -> HashMap<String, Vec<u8>> {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes.to_vec())).expect("zip");
    (0..z.len())
        .map(|i| {
            let mut f = z.by_index(i).expect("entry");
            let mut d = vec![];
            f.read_to_end(&mut d).expect("read");
            (f.name().to_string(), d)
        })
        .collect()
}

fn text(p: &HashMap<String, Vec<u8>>, name: &str) -> String {
    String::from_utf8(p.get(name).unwrap_or_else(|| panic!("missing part {name}")).clone()).expect("utf8")
}

/// The value of attribute `name` in the tag that starts at `tag`.
fn attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let end = tag.find('>').unwrap_or(tag.len());
    let tag = &tag[..end];
    let key = format!(" {name}=\"");
    let at = tag.find(&key)? + key.len();
    Some(&tag[at..at + tag[at..].find('"')?])
}

/// Every `<Relationship>` of a .rels part as (type, resolved part name, external).
fn rels(p: &HashMap<String, Vec<u8>>, part: &str) -> Vec<(String, String, bool)> {
    let (dir, file) = part.rsplit_once('/').unwrap_or(("", part));
    let rels_name = if dir.is_empty() { format!("_rels/{file}.rels") } else { format!("{dir}/_rels/{file}.rels") };
    let Some(d) = p.get(&rels_name) else { return vec![] };
    let s = String::from_utf8(d.clone()).expect("utf8");
    s.match_indices("<Relationship ")
        .map(|(i, _)| {
            let tag = &s[i..];
            let ty = attr(tag, "Type").unwrap_or("").to_string();
            let target = attr(tag, "Target").unwrap_or("");
            let external = attr(tag, "TargetMode") == Some("External");
            (ty, resolve(dir, target), external)
        })
        .collect()
}

fn resolve(dir: &str, target: &str) -> String {
    if let Some(abs) = target.strip_prefix('/') {
        return abs.to_string();
    }
    let mut segs: Vec<&str> = dir.split('/').filter(|s| !s.is_empty()).collect();
    for t in target.split('/') {
        match t {
            ".." => {
                segs.pop();
            }
            "." | "" => {}
            t => segs.push(t),
        }
    }
    segs.join("/")
}

/// The VML parts slide 1 reaches through its `vmlDrawing` relationships.
fn slide_vml(p: &HashMap<String, Vec<u8>>) -> Vec<String> {
    rels(p, "ppt/slides/slide1.xml").into_iter().filter(|(ty, _, ext)| ty == VML_TYPE && !ext).map(|(_, t, _)| t).collect()
}

/// Every `com:legacyDrawing` spid in slide 1 that no `id`/`o:spid` in its VML parts names.
fn dangling_spids(p: &HashMap<String, Vec<u8>>) -> Vec<String> {
    let slide = text(p, "ppt/slides/slide1.xml");
    let vml: Vec<String> = slide_vml(p).iter().filter_map(|n| p.get(n)).map(|d| String::from_utf8_lossy(d).into_owned()).collect();
    slide
        .match_indices("legacyDrawing ")
        .filter_map(|(i, _)| attr(&slide[i..], "spid"))
        .filter(|spid| !vml.iter().any(|v| v.contains(&format!("id=\"{spid}\"")) || v.contains(&format!("o:spid=\"{spid}\""))))
        .map(str::to_string)
        .collect()
}

fn content_type(p: &HashMap<String, Vec<u8>>, part: &str) -> Option<String> {
    let ct = text(p, "[Content_Types].xml");
    let over = ct.match_indices("<Override ").find_map(|(i, _)| {
        let tag = &ct[i..];
        (attr(tag, "PartName") == Some(&format!("/{part}"))).then(|| attr(tag, "ContentType").unwrap_or("").to_string())
    });
    over.or_else(|| {
        let ext = part.rsplit_once('.')?.1.to_ascii_lowercase();
        ct.match_indices("<Default ").find_map(|(i, _)| {
            let tag = &ct[i..];
            (attr(tag, "Extension").map(str::to_ascii_lowercase) == Some(ext.clone())).then(|| attr(tag, "ContentType").unwrap_or("").to_string())
        })
    })
}

#[test]
fn the_input_deck_is_consistent() {
    let p = parts(&deck(true));
    assert_eq!(slide_vml(&p), vec!["ppt/drawings/vmlDrawing1.vml".to_string()]);
    assert!(dangling_spids(&p).is_empty());
}

#[test]
fn a_saved_slide_keeps_the_vml_drawing_its_frame_names() {
    let p = parts(&resave(&deck(true)));
    let slide = text(&p, "ppt/slides/slide1.xml");
    assert!(slide.contains(&format!("spid=\"{SPID}\"")), "the legacy frame is kept");
    let vml = slide_vml(&p);
    assert_eq!(vml.len(), 1, "one VML drawing relationship: {vml:?}");
    let v = text(&p, &vml[0]);
    assert!(v.contains(&format!("id=\"{SPID}\"")) && v.contains("editas=\"orgchart\""), "{v}");
    assert!(v.contains("o:spid=\"_x0000_s2058\""), "VML written verbatim");
    assert_eq!(content_type(&p, &vml[0]).as_deref(), Some("application/vnd.openxmlformats-officedocument.vmlDrawing"));
    assert!(dangling_spids(&p).is_empty());
}

#[test]
fn the_vml_drawing_keeps_its_diagram_text_part() {
    let p = parts(&resave(&deck(true)));
    let vml = slide_vml(&p);
    let kids = rels(&p, &vml[0]);
    let text_parts: Vec<&String> = kids.iter().filter(|(ty, _, ext)| ty == TEXT_TYPE && !ext).map(|(_, t, _)| t).collect();
    assert_eq!(text_parts.len(), 1, "{kids:?}");
    assert_eq!(p.get(text_parts[0]).map(Vec::as_slice), Some(DIAGRAM_TEXT));
    assert_eq!(content_type(&p, text_parts[0]).as_deref(), Some("application/vnd.ms-office.legacyDiagramText"));
    for (_, t, ext) in &kids {
        assert!(*ext || p.contains_key(t), "VML relationship to a missing part {t}");
    }
}

#[test]
fn a_second_save_keeps_it() {
    let p = parts(&resave(&resave(&deck(true))));
    let vml = slide_vml(&p);
    assert_eq!(vml.len(), 1, "{vml:?}");
    assert!(text(&p, "ppt/slides/slide1.xml").contains(&format!("spid=\"{SPID}\"")));
    assert!(dangling_spids(&p).is_empty());
    assert!(rels(&p, &vml[0]).iter().any(|(ty, t, _)| ty == TEXT_TYPE && p.get(t).map(Vec::as_slice) == Some(DIAGRAM_TEXT)));
}

#[test]
fn a_frame_whose_vml_is_missing_is_not_saved_with_a_dangling_spid() {
    let p = parts(&resave(&deck(false)));
    assert_eq!(dangling_spids(&p), Vec::<String>::new());
}

#[test]
fn a_deck_without_legacy_frames_writes_no_vml() {
    let bytes = deckcraft_pptx::export(&defaults::new_presentation(None)).expect("export");
    let p = parts(&resave(&bytes));
    assert!(p.keys().all(|n| !n.ends_with(".vml")), "{:?}", p.keys().collect::<Vec<_>>());
}
