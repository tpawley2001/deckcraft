#![allow(dead_code)]
use deckcraft_model::{LayoutType, defaults};
use quick_xml::{NsReader, events::Event, name::ResolveResult};
use std::collections::BTreeMap;
use std::io::{Cursor, Read, Write};
use std::sync::Arc;
const P: &str = "http://schemas.openxmlformats.org/presentationml/2006/main";
const A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const SLIDE: &str = "ppt/slides/slide1.xml";
const PRES: &str = "ppt/presentation.xml";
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
fn shape(body: &str, paras: &str, geometry: &str) -> String {
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="2" name="probe"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="1270000" cy="1270000"/></a:xfrm>{geometry}</p:spPr><p:txBody><a:bodyPr {body}/><a:lstStyle/>{paras}</p:txBody></p:sp>"#
    )
}
fn twice(bytes: &[u8], name: &str) -> String {
    let mut b = bytes.to_vec();
    for _ in 0..2 {
        let p = deckcraft_pptx::import(&b).expect("import");
        let p: deckcraft_model::Presentation = serde_json::from_slice(&serde_json::to_vec(&p).expect("native encode")).expect("native decode");
        b = deckcraft_pptx::export(&p).expect("save");
    }
    part(&b, name)
}

fn document(bytes: &[u8], name: &str, xml: &str) -> Vec<u8> {
    parse(xml);
    patch(bytes, name, |_| xml.to_string())
}
fn exactly(xml: &str, suffix: &[(&str, &str)], count: usize) {
    let els = parse(xml);
    assert_eq!(selected(&els, suffix).len(), count, "{suffix:?}");
}
const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const P14: &str = "http://schemas.microsoft.com/office/powerpoint/2010/main";
fn notes_base() -> Vec<u8> {
    let mut p = deckcraft_pptx::import(&base()).expect("base import");
    Arc::make_mut(&mut p.slides[0]).notes = deckcraft_model::text::TextBody::from_text("speaker probe");
    deckcraft_pptx::export(&p).expect("notes base")
}
fn full_notes(body: &str, style: &str) -> Vec<u8> {
    let xml = format!(
        r#"<p:notes xmlns:p="{P}" xmlns:a="{A}"><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/><p:sp><p:nvSpPr><p:cNvPr id="3" name="Notes body"/><p:cNvSpPr/><p:nvPr><p:ph type="body" idx="1"/></p:nvPr></p:nvSpPr><p:spPr/><p:txBody><a:bodyPr {body}/><a:lstStyle>{style}</a:lstStyle><a:p><a:r><a:t>speaker probe</a:t></a:r></a:p></p:txBody></p:sp></p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:notes>"#
    );
    document(&notes_base(), "ppt/notesSlides/notesSlide1.xml", &xml)
}
fn pres_props(show: &str) -> Vec<u8> {
    let xml = format!(r#"<p:presentationPr xmlns:p="{P}" xmlns:a="{A}" xmlns:p14="{P14}">{show}</p:presentationPr>"#);
    document(&base(), "ppt/presProps.xml", &xml)
}
fn one_shape(properties: &str) -> Vec<u8> {
    slide("", "", &shape("", "<a:p><a:r><a:t>probe</a:t></a:r></a:p>", properties))
}

#[test]
fn effect_graph_keeps_named_containers_and_references_in_order() {
    let b = one_shape(
        r#"<a:effectDag name="root"><a:cont type="tree" name="first"><a:effect ref="fillLine"/><a:outerShdw dist="38100" dir="2700000" algn="tl"><a:srgbClr val="123456"/></a:outerShdw></a:cont><a:effect ref="first"/></a:effectDag>"#,
    );
    let xml = twice(&b, SLIDE);
    attr(&xml, &[(P, "spPr"), (A, "effectDag")], "name", "root");
    attr(&xml, &[(A, "effectDag"), (A, "cont")], "name", "first");
    attr(&xml, &[(A, "effectDag"), (A, "effect")], "ref", "first");
    attr(&xml, &[(A, "cont"), (A, "effect")], "ref", "fillLine");
    let els = parse(&xml);
    let sequence: Vec<_> = els.iter().filter(|e| e.path.iter().any(|(_, n)| n == "effectDag")).map(|e| e.path.last().unwrap().1.as_str()).collect();
    assert_eq!(sequence, vec!["effectDag", "cont", "effect", "outerShdw", "srgbClr", "effect"]);
    exactly(&xml, &[(P, "spPr"), (A, "effectLst")], 0);
}
#[test]
fn explicit_empty_graph_is_kept_as_an_inheritance_override() {
    let xml = twice(&one_shape("<a:effectDag/>"), SLIDE);
    exactly(&xml, &[(P, "spPr"), (A, "effectDag")], 1);
    exactly(&xml, &[(P, "spPr"), (A, "effectLst")], 0);
}
#[test]
fn ordinary_effect_list_does_not_gain_a_graph() {
    let xml = twice(&one_shape("<a:effectLst/>"), SLIDE);
    exactly(&xml, &[(P, "spPr"), (A, "effectLst")], 1);
    exactly(&xml, &[(P, "spPr"), (A, "effectDag")], 0);
}
