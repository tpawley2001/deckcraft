//! Edge cases for run bookmarks (`a:rPr/@bmk`) and the `history` / `tgtFrame` attributes of
//! `a:hlinkClick` / `a:hlinkMouseOver` (ECMA-376 Part 1 §21.1.2.3.9, §20.1.2.2.23).
use deckcraft_model::text::{Action, Hyperlink, Paragraph, Run, RunProps, TextBody};
use deckcraft_model::{LayoutType, Presentation, Shape, defaults};
use quick_xml::{NsReader, events::Event, name::ResolveResult};
use std::collections::BTreeMap;
use std::io::{Cursor, Read, Write};
use std::sync::Arc;

const A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const P: &str = "http://schemas.openxmlformats.org/presentationml/2006/main";
const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const SLIDE: &str = "ppt/slides/slide1.xml";

/// Attributes of every element whose (namespace, name) path ends with `suffix`.
fn scoped(xml: &str, suffix: &[(&str, &str)]) -> Vec<BTreeMap<String, String>> {
    let mut reader = NsReader::from_str(xml);
    let mut path: Vec<(String, String)> = Vec::new();
    let mut out = Vec::new();
    loop {
        let (ns, event) = reader.read_resolved_event().expect("well-formed XML");
        let is_start = matches!(&event, Event::Start(_));
        match event {
            Event::Start(e) | Event::Empty(e) => {
                let uri = match ns {
                    ResolveResult::Bound(n) => String::from_utf8(n.as_ref().to_vec()).expect("namespace"),
                    _ => String::new(),
                };
                let name = String::from_utf8(e.local_name().as_ref().to_vec()).expect("name");
                let mut here = path.clone();
                here.push((uri, name));
                let tail = here.len().checked_sub(suffix.len()).map(|i| &here[i..]);
                if tail.is_some_and(|t| t.iter().zip(suffix).all(|((u, n), (su, sn))| u == su && n == sn)) {
                    let attrs = e
                        .attributes()
                        .map(|a| {
                            let a = a.expect("attribute");
                            let v = a.normalized_value(quick_xml::XmlVersion::default()).expect("value").into_owned();
                            (String::from_utf8(a.key.as_ref().to_vec()).expect("key"), v)
                        })
                        .collect();
                    out.push(attrs);
                }
                if is_start {
                    path = here;
                }
            }
            Event::End(_) => {
                path.pop();
            }
            Event::Eof => break,
            _ => {}
        }
    }
    out
}

fn deck(runs: Vec<Run>) -> Presentation {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let mut s = defaults::new_slide(&mut p, layout).expect("slide");
    let text = TextBody { paragraphs: vec![Paragraph { runs, ..Default::default() }], ..Default::default() };
    s.shapes.push(Shape { text: Some(text), ..Default::default() });
    p.slides.push(Arc::new(s));
    p
}

fn part(bytes: &[u8], name: &str) -> String {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut s = String::new();
    z.by_name(name).expect("part").read_to_string(&mut s).expect("UTF-8");
    s
}

fn replace_part(bytes: &[u8], name: &str, xml: &str) -> Vec<u8> {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..z.len() {
        let mut e = z.by_index(i).expect("entry");
        let n = e.name().to_owned();
        let mut b = Vec::new();
        e.read_to_end(&mut b).expect("read");
        if n == name {
            b = xml.as_bytes().to_vec();
        }
        out.start_file(n, zip::write::SimpleFileOptions::default()).expect("start");
        out.write_all(&b).expect("write");
    }
    out.finish().expect("finish").into_inner()
}

/// A one-slide deck whose slide holds one text shape with `paras`.
fn slide_with(paras: &str) -> Vec<u8> {
    let xml = format!(
        r#"<p:sld xmlns:p="{P}" xmlns:a="{A}" xmlns:r="{R}"><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/><p:sp><p:nvSpPr><p:cNvPr id="2" name="probe"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="1270000" cy="1270000"/></a:xfrm></p:spPr><p:txBody><a:bodyPr/><a:lstStyle/>{paras}</p:txBody></p:sp></p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>"#
    );
    replace_part(&deckcraft_pptx::export(&deck(Vec::new())).expect("export"), SLIDE, &xml)
}

fn first_runs(p: &Presentation) -> Vec<Run> {
    let shape = p.slides[0].shapes.iter().find(|s| s.text.is_some()).expect("text shape");
    shape.text.as_ref().expect("text").paragraphs[0].runs.clone()
}

/// Import, then save through native JSON, `n` times.
fn cycle(mut bytes: Vec<u8>, n: usize) -> Vec<u8> {
    for _ in 0..n {
        let p = deckcraft_pptx::import(&bytes).expect("import");
        let p: Presentation = serde_json::from_slice(&serde_json::to_vec(&p).expect("encode")).expect("decode");
        bytes = deckcraft_pptx::export(&p).expect("export");
    }
    bytes
}

#[test]
fn empty_and_absent_bookmarks_write_nothing() {
    let bytes = slide_with(r#"<a:p><a:r><a:rPr bmk=""/><a:t>Empty</a:t></a:r><a:r><a:rPr/><a:t>None</a:t></a:r></a:p>"#);
    let p = deckcraft_pptx::import(&bytes).expect("import");
    assert!(first_runs(&p).iter().all(|r| r.props.bookmark.is_none()));
    let xml = part(&cycle(bytes, 1), SLIDE);
    // Both runs keep their text; a run with no own properties may omit `a:rPr` (§21.1.2.3.8).
    assert_eq!(scoped(&xml, &[(A, "r")]).len(), 2);
    assert!(scoped(&xml, &[(A, "r"), (A, "rPr")]).iter().all(|a| !a.contains_key("bmk")));
}

#[test]
fn bookmark_names_with_xml_special_characters_round_trip() {
    let name = r#"Q&A <"one"> 'two'"#;
    let run = Run::with("Target", RunProps { bookmark: Some(name.into()), ..Default::default() });
    let bytes = cycle(deckcraft_pptx::export(&deck(vec![run, Run::with("Plain", RunProps::default())])).expect("export"), 2);
    let xml = part(&bytes, SLIDE);
    let names: Vec<_> = scoped(&xml, &[(A, "r"), (A, "rPr")]).into_iter().filter_map(|a| a.get("bmk").cloned()).collect();
    assert_eq!(names, vec![name.to_string()]);
    let runs = first_runs(&deckcraft_pptx::import(&bytes).expect("import"));
    assert_eq!(runs.iter().map(|r| r.props.bookmark.as_deref()).collect::<Vec<_>>(), vec![Some(name), None]);
}

#[test]
fn list_style_bookmarks_are_not_inherited_by_runs() {
    let mut level = RunProps { bookmark: Some("style-mark".into()), bold: Some(true), ..Default::default() };
    let mut own = RunProps::default();
    own.inherit(&level);
    assert_eq!(own.bold, Some(true), "ordinary properties inherit");
    assert_eq!(own.bookmark, None, "a bookmark names its own run only");
    level.bookmark = None;
    let mut marked = RunProps { bookmark: Some("mine".into()), ..Default::default() };
    marked.inherit(&level);
    assert_eq!(marked.bookmark.as_deref(), Some("mine"));
}

#[test]
fn explicit_history_on_is_kept_apart_from_absent() {
    let paras = r#"<a:p><a:r><a:rPr><a:hlinkClick r:id="" action="ppaction://hlinkshowjump?jump=nextslide" history="1"/><a:hlinkMouseOver r:id="" action="ppaction://hlinkshowjump?jump=previousslide"/></a:rPr><a:t>Go</a:t></a:r></a:p>"#;
    let bytes = slide_with(paras);
    let runs = first_runs(&deckcraft_pptx::import(&bytes).expect("import"));
    assert_eq!(runs[0].props.link.as_ref().and_then(|l| l.history), Some(true));
    assert_eq!(runs[0].props.hover.as_ref().and_then(|l| l.history), None);
    let xml = part(&cycle(bytes, 2), SLIDE);
    let click = scoped(&xml, &[(A, "rPr"), (A, "hlinkClick")]);
    let hover = scoped(&xml, &[(A, "rPr"), (A, "hlinkMouseOver")]);
    assert_eq!((click.len(), hover.len()), (1, 1));
    assert_eq!(click[0].get("history").map(String::as_str), Some("1"));
    assert!(!hover[0].contains_key("history"));
    assert!(!click[0].contains_key("tgtFrame") && !hover[0].contains_key("tgtFrame"));
}

#[test]
fn target_frame_names_with_xml_special_characters_round_trip() {
    let frame = r#"a&b<"c">"#;
    let link = Hyperlink {
        action: Action::Url { url: "https://example.org/".into() },
        tooltip: String::new(),
        highlight_click: false,
        sound: None,
        stop_sound: false,
        zoom_return: None,
        history: Some(false),
        target_frame: Some(frame.into()),
    };
    let run = Run::with("Go", RunProps { link: Some(link), ..Default::default() });
    let xml = part(&cycle(deckcraft_pptx::export(&deck(vec![run])).expect("export"), 2), SLIDE);
    let click = scoped(&xml, &[(A, "rPr"), (A, "hlinkClick")]);
    assert_eq!(click.len(), 1);
    assert_eq!(click[0].get("tgtFrame").map(String::as_str), Some(frame));
    assert_eq!(click[0].get("history").map(String::as_str), Some("0"));
}

#[test]
fn native_documents_without_the_fields_still_load() {
    let old = strip_new(serde_json::to_value(sample_link()).expect("encode"));
    let link: Hyperlink = serde_json::from_value(old).expect("old hyperlink");
    assert_eq!((link.action, link.history, link.target_frame), (Action::NextSlide, None, None));
    let unset = serde_json::to_value(Hyperlink { history: None, target_frame: None, ..sample_link() }).expect("encode");
    assert!(unset.get("history").is_none() && unset.get("targetFrame").is_none(), "unset fields are not written");
    let props: RunProps = serde_json::from_str(r#"{"bold":true}"#).expect("old run props");
    assert_eq!((props.bold, props.bookmark), (Some(true), None));
}

fn sample_link() -> Hyperlink {
    Hyperlink {
        action: Action::NextSlide,
        tooltip: String::new(),
        highlight_click: false,
        sound: None,
        stop_sound: false,
        zoom_return: None,
        history: Some(true),
        target_frame: Some("f".into()),
    }
}

/// A current hyperlink's JSON without the navigation fields: what an older build wrote.
fn strip_new(mut v: serde_json::Value) -> serde_json::Value {
    if let Some(o) = v.as_object_mut() {
        o.remove("history");
        o.remove("targetFrame");
    }
    v
}
