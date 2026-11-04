//! Laser pointer colour (`p14:laserClr`) and browsed-show scrollbar (`p:browse/@showScrollbar`):
//! every colour kind, sibling `p:showPr` extensions, and edits through the model.
use deckcraft_model::{ColorBase, LayoutType, Rgba, defaults};
use quick_xml::{NsReader, events::Event, name::ResolveResult};
use std::collections::BTreeMap;
use std::io::{Cursor, Read, Write};
use std::sync::Arc;

const P: &str = "http://schemas.openxmlformats.org/presentationml/2006/main";
const A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const P14: &str = "http://schemas.microsoft.com/office/powerpoint/2010/main";
const PROPS: &str = "ppt/presProps.xml";
const LASER: &str = "{EC167BDD-8182-4AB7-AECC-EB403E3ABB37}";
const MEDIA: &str = "{2FDB2607-1784-4EEB-B798-7EB5836EED8A}";

type Path = Vec<(String, String)>;

/// Every element as (namespace-resolved path, attributes).
fn parse(xml: &str) -> Vec<(Path, BTreeMap<String, String>)> {
    let mut reader = NsReader::from_str(xml);
    let mut path: Path = Vec::new();
    let mut out = Vec::new();
    loop {
        let (ns, event) = reader.read_resolved_event().expect("well-formed XML");
        let start = matches!(event, Event::Start(_));
        match event {
            Event::Start(e) | Event::Empty(e) => {
                let uri = match ns {
                    ResolveResult::Bound(n) => String::from_utf8(n.as_ref().to_vec()).expect("namespace"),
                    ResolveResult::Unbound => String::new(),
                    ResolveResult::Unknown(_) => panic!("unbound prefix"),
                };
                let mut here = path.clone();
                here.push((uri, String::from_utf8(e.local_name().as_ref().to_vec()).expect("name")));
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
                if start {
                    path = here.clone();
                }
                out.push((here, attrs));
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

fn select(xml: &str, suffix: &[(&str, &str)]) -> Vec<BTreeMap<String, String>> {
    parse(xml)
        .into_iter()
        .filter(|(p, _)| p.len() >= suffix.len() && p[p.len() - suffix.len()..].iter().zip(suffix).all(|((n, l), (sn, sl))| n == sn && l == sl))
        .map(|(_, a)| a)
        .collect()
}

fn base() -> Vec<u8> {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let s = defaults::new_slide(&mut p, layout).expect("slide");
    p.slides.push(Arc::new(s));
    deckcraft_pptx::export(&p).expect("export")
}

fn with_props(show: &str) -> Vec<u8> {
    let xml = format!(r#"<p:presentationPr xmlns:p="{P}" xmlns:a="{A}" xmlns:p14="{P14}">{show}</p:presentationPr>"#);
    let mut z = zip::ZipArchive::new(Cursor::new(base())).expect("zip");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..z.len() {
        let mut e = z.by_index(i).expect("entry");
        let name = e.name().to_owned();
        let mut b = Vec::new();
        e.read_to_end(&mut b).expect("read");
        if name == PROPS {
            b = xml.clone().into_bytes();
        }
        out.start_file(name, zip::write::SimpleFileOptions::default()).expect("start");
        out.write_all(&b).expect("write");
    }
    out.finish().expect("finish").into_inner()
}

fn props(bytes: &[u8]) -> String {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut s = String::new();
    z.by_name(PROPS).expect("part").read_to_string(&mut s).expect("UTF-8");
    s
}

fn native(p: &deckcraft_model::Presentation) -> deckcraft_model::Presentation {
    serde_json::from_slice(&serde_json::to_vec(p).expect("encode")).expect("decode")
}

fn twice(bytes: &[u8]) -> String {
    let mut b = bytes.to_vec();
    for _ in 0..2 {
        b = deckcraft_pptx::export(&native(&deckcraft_pptx::import(&b).expect("import"))).expect("save");
    }
    props(&b)
}

fn laser(colour: &str) -> String {
    format!(r#"<p:showPr><p:present/><p:sldAll/><p:extLst><p:ext uri="{LASER}"><p14:laserClr>{colour}</p14:laserClr></p:ext></p:extLst></p:showPr>"#)
}

const LASER_CLR: &[(&str, &str)] = &[(P, "showPr"), (P, "extLst"), (P, "ext"), (P14, "laserClr")];

fn under_laser<'a>(leaf: &[(&'a str, &'a str)]) -> Vec<(&'a str, &'a str)> {
    LASER_CLR.iter().chain(leaf).copied().collect()
}

#[test]
fn rgb_laser_colour_survives_and_drives_the_pointer() {
    let bytes = with_props(&laser(r#"<a:srgbClr val="00B050"/>"#));
    let p = deckcraft_pptx::import(&bytes).expect("import");
    assert_eq!(p.show.laser_color, Rgba::rgb(0x00, 0xB0, 0x50));
    let xml = twice(&bytes);
    let found = select(&xml, &under_laser(&[(A, "srgbClr")]));
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].get("val").map(String::as_str), Some("00B050"));
}

#[test]
fn preset_laser_colour_keeps_its_name_and_transform() {
    let xml = twice(&with_props(&laser(r#"<a:prstClr val="blue"><a:alpha val="50000"/></a:prstClr>"#)));
    let found = select(&xml, &under_laser(&[(A, "prstClr")]));
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].get("val").map(String::as_str), Some("blue"));
    let alpha = select(&xml, &under_laser(&[(A, "prstClr"), (A, "alpha")]));
    assert_eq!(alpha.len(), 1);
    assert_eq!(alpha[0].get("val").map(String::as_str), Some("50000"));
    assert!(select(&xml, &under_laser(&[(A, "srgbClr")])).is_empty(), "preset must not flatten to RGB");
}

#[test]
fn sibling_show_extension_is_kept_once_beside_the_laser_colour() {
    let show = format!(
        r#"<p:showPr><p:present/><p:sldAll/><p:extLst><p:ext uri="{MEDIA}"><p14:showMediaCtrls val="0"/></p:ext><p:ext uri="{LASER}"><p14:laserClr><a:schemeClr val="accent1"/></p14:laserClr></p:ext></p:extLst></p:showPr>"#
    );
    let xml = twice(&with_props(&show));
    let exts = select(&xml, &[(P, "showPr"), (P, "extLst"), (P, "ext")]);
    let uris: Vec<_> = exts.iter().filter_map(|a| a.get("uri").map(String::as_str)).collect();
    assert_eq!(uris.iter().filter(|u| **u == LASER).count(), 1, "{uris:?}");
    assert_eq!(uris.iter().filter(|u| **u == MEDIA).count(), 1, "{uris:?}");
    let media = select(&xml, &[(P, "showPr"), (P, "extLst"), (P, "ext"), (P14, "showMediaCtrls")]);
    assert_eq!(media.len(), 1);
    assert_eq!(media[0].get("val").map(String::as_str), Some("0"));
    // Nothing leaks into presentationPr's own extension list.
    assert!(select(&xml, &[(P, "presentationPr"), (P, "extLst"), (P, "ext"), (P14, "laserClr")]).is_empty());
}

#[test]
fn no_laser_colour_writes_no_show_extension_list() {
    let xml = twice(&with_props(r#"<p:showPr><p:present/><p:sldAll/><p:penClr><a:srgbClr val="FF0000"/></p:penClr></p:showPr>"#));
    assert!(select(&xml, &[(P, "showPr"), (P, "extLst")]).is_empty());
}

#[test]
fn edited_laser_colour_and_scrollbar_are_written() {
    let bytes = with_props(&laser(r#"<a:schemeClr val="accent3"><a:lumMod val="60000"/></a:schemeClr>"#));
    let mut p = deckcraft_pptx::import(&bytes).expect("import");
    let c = p.show.laser_color_ref.as_mut().expect("laser colour read");
    c.base = ColorBase::Rgb { rgb: Rgba::rgb(0x12, 0x34, 0x56) };
    c.mods.clear();
    p.show.show_type = "browsed".into();
    p.show.browse_scrollbar = Some(false);
    let xml = props(&deckcraft_pptx::export(&native(&p)).expect("save"));
    let rgb = select(&xml, &under_laser(&[(A, "srgbClr")]));
    assert_eq!(rgb.len(), 1);
    assert_eq!(rgb[0].get("val").map(String::as_str), Some("123456"));
    assert!(select(&xml, &under_laser(&[(A, "schemeClr")])).is_empty());
    let browse = select(&xml, &[(P, "showPr"), (P, "browse")]);
    assert_eq!(browse.len(), 1);
    assert_eq!(browse[0].get("showScrollbar").map(String::as_str), Some("0"));
}

#[test]
fn switching_away_from_browsed_drops_the_scrollbar() {
    let mut p = deckcraft_pptx::import(&with_props(r#"<p:showPr><p:browse showScrollbar="0"/><p:sldAll/></p:showPr>"#)).expect("import");
    assert_eq!(p.show.browse_scrollbar, Some(false));
    p.show.show_type = "kiosk".into();
    let xml = props(&deckcraft_pptx::export(&p).expect("save"));
    assert!(select(&xml, &[(P, "showPr"), (P, "browse")]).is_empty());
    assert_eq!(select(&xml, &[(P, "showPr"), (P, "kiosk")]).len(), 1);
}
