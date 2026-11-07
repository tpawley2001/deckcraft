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
fn twice(bytes: &[u8], name: &str) -> String {
    let mut b = bytes.to_vec();
    for _ in 0..2 {
        let p = deckcraft_pptx::import(&b).expect("import");
        b = deckcraft_pptx::export(&p).expect("save");
    }
    part(&b, name)
}

const PROPS: &str = "ppt/presProps.xml";
const GUIDES_EXT: &str = r#"<p:extLst><p:ext uri="{EFAFB233-063F-42B5-8137-9DF3F51BA10A}"><p15:sldGuideLst xmlns:p15="http://schemas.microsoft.com/office/powerpoint/2012/main"/></p:ext></p:extLst>"#;

/// The local names of `p:presentation`'s children, in document order.
fn children(xml: &str) -> Vec<String> {
    parse(xml).into_iter().filter(|e| e.path.len() == 2 && e.path[0].1 == "presentation").map(|e| e.path[1].1.clone()).collect()
}
fn pos(kids: &[String], name: &str) -> usize {
    kids.iter().position(|k| k == name).unwrap_or_else(|| panic!("no p:{name} in {kids:?}"))
}
fn count(xml: &str, path: &[(&str, &str)]) -> usize {
    selected(&parse(xml), path).len()
}
fn with_pres(before_dts: &str, after_dts: &str) -> Vec<u8> {
    patch(&base(), PRES, |s| {
        assert!(s.contains("</p:defaultTextStyle>") && !s.contains("<p:extLst"), "base presentation.xml changed shape");
        s.replace("<p:defaultTextStyle", &format!("{before_dts}<p:defaultTextStyle"))
            .replace("</p:defaultTextStyle>", &format!("</p:defaultTextStyle>{after_dts}"))
    })
}

const LEGACY_VERIFIER: [(&str, &str); 7] = [
    ("cryptProviderType", "rsaAES"),
    ("cryptAlgorithmClass", "hash"),
    ("cryptAlgorithmType", "typeAny"),
    ("cryptAlgorithmSid", "14"),
    ("spinCount", "100000"),
    ("saltData", "q6pkL1Jdc6mXgzmfQAHBTg=="),
    ("hashData", "D4f4kNnJ9WJwEmWkrj7Kq0pqTWnI2Ilq0yYKp4R7Lq0V8jpd9P2sWAXrWqVlJCfB3Ae5WWzN8xcRZZhxw+uQSg=="),
];
const MODERN_VERIFIER: [(&str, &str); 4] = [
    ("algorithmName", "SHA-512"),
    ("hashValue", "D4f4kNnJ9WJwEmWkrj7Kq0pqTWnI2Ilq0yYKp4R7Lq0V8jpd9P2sWAXrWqVlJCfB3Ae5WWzN8xcRZZhxw+uQSg=="),
    ("saltValue", "q6pkL1Jdc6mXgzmfQAHBTg=="),
    ("spinValue", "100000"),
];
fn verifier(attrs: &[(&str, &str)]) -> String {
    let a: Vec<String> = attrs.iter().map(|(k, v)| format!(r#"{k}="{v}""#)).collect();
    format!("<p:modifyVerifier {}/>", a.join(" "))
}

/// A "password to modify" (ECMA-376 Part 1 §19.2.1.19, as PowerPoint 2010+ writes it) must survive
/// saving: dropping it silently removes the author's write protection.
#[test]
fn modify_verifier_legacy_attributes_survive() {
    let xml = twice(&with_pres("", &format!("{}{GUIDES_EXT}", verifier(&LEGACY_VERIFIER))), PRES);
    for (k, v) in LEGACY_VERIFIER {
        attr(&xml, &[(P, "presentation"), (P, "modifyVerifier")], k, v);
    }
    // Schema order (CT_Presentation): defaultTextStyle, modifyVerifier, extLst.
    let kids = children(&xml);
    assert!(pos(&kids, "defaultTextStyle") < pos(&kids, "modifyVerifier"), "{kids:?}");
    assert!(pos(&kids, "modifyVerifier") < pos(&kids, "extLst"), "{kids:?}");
}

/// The newer attribute set (algorithmName/hashValue/saltValue/spinValue) is kept as well, and no
/// attribute the file did not have is invented.
#[test]
fn modify_verifier_modern_attributes_survive() {
    let xml = twice(&with_pres("", &verifier(&MODERN_VERIFIER)), PRES);
    for (k, v) in MODERN_VERIFIER {
        attr(&xml, &[(P, "presentation"), (P, "modifyVerifier")], k, v);
    }
    for (k, _) in LEGACY_VERIFIER {
        absent(&xml, &[(P, "presentation"), (P, "modifyVerifier")], k);
    }
}

#[test]
fn no_modify_verifier_or_kinsoku_is_invented() {
    let xml = twice(&base(), PRES);
    assert_eq!(count(&xml, &[(P, "presentation"), (P, "modifyVerifier")]), 0);
    assert_eq!(count(&xml, &[(P, "presentation"), (P, "kinsoku")]), 0);
}

/// East Asian line-breaking rules (§19.2.1.17): the characters a line may not start or end with.
#[test]
fn kinsoku_survives_before_default_text_style() {
    let k = r#"<p:kinsoku lang="ja-JP" invalStChars="!%),.:;?]}¢°’”‰′″℃、。々〉》」』】〕ゝゞ・ヽヾ！％），．：；？］｝｡｣､･ﾞﾟ￠" invalEndChars="$([\{£¥‘“〈《「『【〔＄（［｛｢￡￥"/>"#;
    let xml = twice(&with_pres(k, ""), PRES);
    attr(&xml, &[(P, "presentation"), (P, "kinsoku")], "lang", "ja-JP");
    attr(&xml, &[(P, "presentation"), (P, "kinsoku")], "invalStChars", "!%),.:;?]}¢°’”‰′″℃、。々〉》」』】〕ゝゞ・ヽヾ！％），．：；？］｝｡｣､･ﾞﾟ￠");
    attr(&xml, &[(P, "presentation"), (P, "kinsoku")], "invalEndChars", "$([\\{£¥‘“〈《「『【〔＄（［｛｢￡￥");
    let kids = children(&xml);
    assert!(pos(&kids, "kinsoku") < pos(&kids, "defaultTextStyle"), "{kids:?}");
}

/// A kinsoku element with only the required invalStChars/invalEndChars (no lang) stays without lang.
#[test]
fn kinsoku_without_lang_stays_without_lang() {
    let xml = twice(&with_pres(r#"<p:kinsoku invalStChars="!)" invalEndChars="(["/>"#, ""), PRES);
    attr(&xml, &[(P, "presentation"), (P, "kinsoku")], "invalStChars", "!)");
    attr(&xml, &[(P, "presentation"), (P, "kinsoku")], "invalEndChars", "([");
    absent(&xml, &[(P, "presentation"), (P, "kinsoku")], "lang");
}

/// "Browsed at a kiosk" restarts after `restart` ms of inactivity (§19.2.1.18; default 300000).
#[test]
fn kiosk_restart_survives() {
    let b = patch(&base(), PROPS, |s| {
        assert!(s.contains("<p:present/>"), "base presProps.xml changed shape: {s}");
        s.replace("<p:present/>", r#"<p:kiosk restart="60000"/>"#)
    });
    let xml = twice(&b, PROPS);
    attr(&xml, &[(P, "showPr"), (P, "kiosk")], "restart", "60000");
}

#[test]
fn kiosk_without_restart_writes_none() {
    let b = patch(&base(), PROPS, |s| s.replace("<p:present/>", "<p:kiosk/>"));
    let xml = twice(&b, PROPS);
    absent(&xml, &[(P, "showPr"), (P, "kiosk")], "restart");
}
