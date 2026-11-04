//! Edge cases for `p:presentation/@rtl` and `@serverZoom`: invalid input, edits and old native
//! files.
use deckcraft_model::{LayoutType, Presentation, PresentationOptions, defaults};
use quick_xml::{NsReader, events::Event, name::ResolveResult};
use std::collections::BTreeMap;
use std::io::{Cursor, Read, Write};
use std::sync::Arc;

const P: &str = "http://schemas.openxmlformats.org/presentationml/2006/main";
const PRES: &str = "ppt/presentation.xml";

/// The attributes of the one `p:presentation` element in `xml`.
fn presentation_attrs(xml: &str) -> BTreeMap<String, String> {
    let mut reader = NsReader::from_str(xml);
    let mut found = Vec::new();
    loop {
        let (ns, event) = reader.read_resolved_event().expect("well-formed XML");
        match event {
            Event::Start(e) | Event::Empty(e) => {
                let is_p = matches!(ns, ResolveResult::Bound(n) if n.as_ref() == P.as_bytes());
                if is_p && e.local_name().as_ref() == b"presentation" {
                    let attrs = e
                        .attributes()
                        .map(|a| {
                            let a = a.expect("attribute");
                            (String::from_utf8(a.key.as_ref().to_vec()).expect("key"), String::from_utf8(a.value.to_vec()).expect("value"))
                        })
                        .collect();
                    found.push(attrs);
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    assert_eq!(found.len(), 1, "one p:presentation");
    found.pop().unwrap_or_default()
}

fn base() -> Presentation {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let s = defaults::new_slide(&mut p, layout).expect("slide");
    p.slides.push(Arc::new(s));
    p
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

fn with_attrs(attrs: &str) -> Vec<u8> {
    let bytes = deckcraft_pptx::export(&base()).expect("export");
    patch(&bytes, PRES, |s| s.replacen("<p:presentation ", &format!("<p:presentation {attrs} "), 1))
}

#[test]
fn invalid_values_are_dropped_not_guessed() {
    for (attrs, rtl, zoom) in [
        (r#"rtl="yes" serverZoom="abc""#, None, None),
        (r#"rtl="" serverZoom="""#, None, None),
        (r#"rtl="2" serverZoom="12.5""#, None, None),
        (r#"rtl="1" serverZoom="99999999999""#, Some(true), None),
        (r#"rtl="false" serverZoom="50%""#, Some(false), None),
        (r#"rtl=" 0 " serverZoom=" 125000 ""#, Some(false), Some(125000)),
    ] {
        let p = deckcraft_pptx::import(&with_attrs(attrs)).expect("import");
        assert_eq!(p.options.rtl, rtl, "{attrs}");
        assert_eq!(p.options.server_zoom, zoom, "{attrs}");
        let out = presentation_attrs(&part(&deckcraft_pptx::export(&p).expect("save"), PRES));
        assert_eq!(out.get("rtl").map(String::as_str), rtl.map(|b| if b { "1" } else { "0" }), "{attrs}");
        assert_eq!(out.get("serverZoom").cloned(), zoom.map(|z| z.to_string()), "{attrs}");
    }
}

#[test]
fn edited_settings_are_written_and_cleared() {
    let mut p = base();
    p.options.rtl = Some(true);
    p.options.server_zoom = Some(75000);
    let attrs = presentation_attrs(&part(&deckcraft_pptx::export(&p).expect("save"), PRES));
    assert_eq!(attrs.get("rtl").map(String::as_str), Some("1"));
    assert_eq!(attrs.get("serverZoom").map(String::as_str), Some("75000"));
    p.options.rtl = None;
    p.options.server_zoom = None;
    let attrs = presentation_attrs(&part(&deckcraft_pptx::export(&p).expect("save"), PRES));
    assert!(!attrs.contains_key("rtl"));
    assert!(!attrs.contains_key("serverZoom"));
}

#[test]
fn native_options_without_the_fields_still_load() {
    let o: PresentationOptions = serde_json::from_str(r#"{"compatMode":true}"#).expect("old options decode");
    assert_eq!(o.rtl, None);
    assert_eq!(o.server_zoom, None);
    assert_eq!(o.compat_mode, Some(true));
    let o = PresentationOptions { rtl: Some(false), server_zoom: Some(50000), ..Default::default() };
    let json = serde_json::to_string(&o).expect("encode");
    assert_eq!(serde_json::from_str::<PresentationOptions>(&json).expect("decode"), o);
}
