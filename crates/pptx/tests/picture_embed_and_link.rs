//! Pictures that both embed a copy and link their source (`a:blip` with `r:embed` and `r:link`,
//! ECMA-376 Part 1 §20.1.8.13) keep the link on save.
#![allow(dead_code)]
use deckcraft_model::{LayoutType, defaults};
use quick_xml::{NsReader, events::Event, name::ResolveResult};
use std::collections::BTreeMap;
use std::io::{Cursor, Read, Write};
use std::sync::Arc;
const P: &str = "http://schemas.openxmlformats.org/presentationml/2006/main";
const A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const SLIDE: &str = "ppt/slides/slide1.xml";
#[derive(Debug)]
struct Element {
    path: Vec<(String, String)>,
    attrs: BTreeMap<String, String>,
}
fn parse(xml: &str) -> Vec<Element> {
    let mut reader = NsReader::from_str(xml);
    let mut path = Vec::new();
    let mut out = Vec::new();
    loop {
        let (ns, event) = reader.read_resolved_event().expect("well-formed XML");
        let is_start = matches!(&event, Event::Start(_));
        match event {
            Event::Start(e) | Event::Empty(e) => {
                let uri = match ns {
                    ResolveResult::Bound(n) => String::from_utf8(n.as_ref().to_vec()).expect("namespace"),
                    ResolveResult::Unbound => String::new(),
                    ResolveResult::Unknown(_) => panic!("unbound prefix"),
                };
                let name = String::from_utf8(e.local_name().as_ref().to_vec()).expect("name");
                let attrs = e
                    .attributes()
                    .map(|a| {
                        let a = a.expect("attribute");
                        (
                            String::from_utf8(a.key.as_ref().to_vec()).expect("key"),
                            a.normalized_value(quick_xml::XmlVersion::default()).expect("value").into_owned(),
                        )
                    })
                    .collect();
                let mut here = path.clone();
                here.push((uri, name));
                if is_start {
                    path = here.clone();
                }
                out.push(Element { path: here, attrs });
            }
            Event::End(_) => {
                path.pop().expect("balanced XML");
            }
            Event::Eof => break,
            _ => {}
        }
    }
    assert!(path.is_empty());
    out
}
fn selected<'a>(els: &'a [Element], suffix: &[(&str, &str)]) -> Vec<&'a Element> {
    els.iter()
        .filter(|e| {
            e.path.len() >= suffix.len() && e.path[e.path.len() - suffix.len()..].iter().zip(suffix).all(|((ns, n), (s, t))| ns == s && n == t)
        })
        .collect()
}
fn attr(xml: &str, path: &[(&str, &str)], key: &str, value: &str) {
    let els = parse(xml);
    let found = selected(&els, path);
    assert_eq!(found.len(), 1, "unique scoped element {path:?}: {found:?}");
    assert_eq!(found[0].attrs.get(key).map(String::as_str), Some(value), "{path:?}/@{key}");
}
fn absent(xml: &str, path: &[(&str, &str)], key: &str) {
    let els = parse(xml);
    let found = selected(&els, path);
    assert_eq!(found.len(), 1);
    assert!(!found[0].attrs.contains_key(key), "unexpected {key}");
}
fn base() -> Vec<u8> {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let s = defaults::new_slide(&mut p, layout).expect("slide");
    p.slides.push(Arc::new(s));
    deckcraft_pptx::export(&p).expect("export")
}
fn part(bytes: &[u8], name: &str) -> String {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut s = String::new();
    z.by_name(name).expect("part").read_to_string(&mut s).expect("UTF-8");
    s
}
fn patch(bytes: &[u8], name: &str, f: impl Fn(&str) -> String) -> Vec<u8> {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..z.len() {
        let mut e = z.by_index(i).expect("entry");
        let n = e.name().to_owned();
        let mut b = Vec::new();
        e.read_to_end(&mut b).expect("read");
        if n == name {
            b = f(std::str::from_utf8(&b).expect("xml")).into_bytes();
        }
        out.start_file(n, zip::write::SimpleFileOptions::default()).expect("start");
        out.write_all(&b).expect("write");
    }
    out.finish().expect("finish").into_inner()
}
fn slide(root_attrs: &str, bg: &str, shapes: &str) -> Vec<u8> {
    let xml = format!(
        r#"<p:sld xmlns:p="{P}" xmlns:a="{A}" {root_attrs}><p:cSld>{bg}<p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{shapes}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>"#
    );
    parse(&xml);
    patch(&base(), SLIDE, |_| xml.clone())
}
fn add(bytes: &[u8], name: &str, data: &[u8]) -> Vec<u8> {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..z.len() {
        let mut e = z.by_index(i).expect("entry");
        let n = e.name().to_owned();
        let mut b = Vec::new();
        e.read_to_end(&mut b).expect("read");
        out.start_file(n, zip::write::SimpleFileOptions::default()).expect("start");
        out.write_all(&b).expect("write");
    }
    out.start_file(name, zip::write::SimpleFileOptions::default()).expect("start");
    out.write_all(data).expect("write");
    out.finish().expect("finish").into_inner()
}
fn twice(bytes: &[u8]) -> Vec<u8> {
    let mut b = bytes.to_vec();
    for _ in 0..2 {
        let p = deckcraft_pptx::import(&b).expect("import");
        let p: deckcraft_model::Presentation = serde_json::from_slice(&serde_json::to_vec(&p).expect("native encode")).expect("native decode");
        b = deckcraft_pptx::export(&p).expect("save");
    }
    b
}
const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const RELS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const SLIDE_RELS: &str = "ppt/slides/_rels/slide1.xml.rels";
const LINK: &str = "file:///C:/Pictures/source%20logo.png";
#[rustfmt::skip]
const PNG: &[u8] = &[137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0, 0, 0, 144, 119, 83, 222, 0, 0, 0, 12, 73, 68, 65, 84, 120, 156, 99, 248, 207, 192, 0, 0, 3, 1, 1, 0, 201, 254, 146, 239, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130];

/// A one-picture deck whose blip carries the given relationship attributes; `rels` are added to the slide.
fn picture(blip_attrs: &str, rels: &str) -> Vec<u8> {
    let pic = format!(
        r#"<p:pic><p:nvPicPr><p:cNvPr id="2" name="probe"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr><p:blipFill><a:blip xmlns:r="{R}" {blip_attrs}/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="1270000" cy="1270000"/></a:xfrm><a:prstGeom prst="rect"/></p:spPr></p:pic>"#
    );
    let b = slide("", "", &pic);
    let b = add(&b, "ppt/media/probe1.png", PNG);
    let b = patch(&b, "[Content_Types].xml", |xml| {
        if xml.contains(r#"Extension="png""#) {
            xml.to_string()
        } else {
            xml.replacen("<Default ", r#"<Default Extension="png" ContentType="image/png"/><Default "#, 1)
        }
    });
    patch(&b, SLIDE_RELS, |xml| xml.replace("</Relationships>", &format!("{rels}</Relationships>")))
}
const EMBED_REL: &str = r#"<Relationship Id="probe-embed" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="../media/probe1.png"/>"#;
fn link_rel() -> String {
    format!(
        r#"<Relationship Id="probe-link" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="{LINK}" TargetMode="External"/>"#
    )
}
/// (Target, TargetMode) of relationship `id` in the slide's rels.
fn rel(bytes: &[u8], id: &str) -> (String, Option<String>) {
    let els = parse(&part(bytes, SLIDE_RELS));
    let r = selected(&els, &[(RELS, "Relationship")])
        .into_iter()
        .find(|e| e.attrs.get("Id").map(String::as_str) == Some(id))
        .unwrap_or_else(|| panic!("relationship {id}"));
    (r.attrs["Target"].clone(), r.attrs.get("TargetMode").cloned())
}
fn blip(bytes: &[u8]) -> BTreeMap<String, String> {
    let els = parse(&part(bytes, SLIDE));
    let found = selected(&els, &[(P, "blipFill"), (A, "blip")]);
    assert_eq!(found.len(), 1, "one picture blip");
    found[0].attrs.clone()
}

#[test]
fn embedded_and_linked_picture_keeps_both() {
    let out = twice(&picture(r#"r:embed="probe-embed" r:link="probe-link""#, &format!("{EMBED_REL}{}", link_rel())));
    let a = blip(&out);
    let embed = a.get("r:embed").expect("r:embed kept");
    let link = a.get("r:link").expect("r:link kept alongside r:embed");
    let (et, em) = rel(&out, embed);
    assert!(et.ends_with(".png") && em.is_none(), "embedded copy is an internal part: {et} {em:?}");
    assert_eq!(rel(&out, link), (LINK.to_string(), Some("External".to_string())), "link target unchanged");
}

#[test]
fn link_only_picture_is_unchanged() {
    let out = twice(&picture(r#"r:link="probe-link""#, &link_rel()));
    let a = blip(&out);
    assert!(!a.contains_key("r:embed"), "link-only picture gains no embed: {a:?}");
    assert_eq!(rel(&out, &a["r:link"]), (LINK.to_string(), Some("External".to_string())));
}

#[test]
fn embed_only_picture_gains_no_link() {
    let out = twice(&picture(r#"r:embed="probe-embed""#, EMBED_REL));
    let a = blip(&out);
    assert!(a.contains_key("r:embed"));
    assert!(!a.contains_key("r:link"), "embed-only picture gains no link: {a:?}");
}
