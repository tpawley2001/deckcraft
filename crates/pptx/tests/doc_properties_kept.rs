//! Document properties survive open and save: the extended properties of a Strict Open XML file
//! (its relationship type is `.../relationships/extendedProperties`), and the core/extended fields
//! that File ▸ Properties shows but the model didn't keep (last printed, language, content status,
//! version, identifier, manager, hyperlink base).

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_model::{LayoutType, defaults};

fn deck() -> Vec<u8> {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let slide = defaults::new_slide(&mut p, layout).expect("slide");
    p.slides.push(Arc::new(slide));
    deckcraft_pptx::export(&p).expect("export")
}

/// Rewrite the named parts (`f` gets the part name and its text; `None` keeps the part as is).
fn rewrite(bytes: &[u8], f: impl Fn(&str, &str) -> Option<String>) -> Vec<u8> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..zip.len() {
        let mut e = zip.by_index(i).expect("entry");
        let name = e.name().to_string();
        let mut d = vec![];
        e.read_to_end(&mut d).expect("read");
        if let Ok(s) = std::str::from_utf8(&d)
            && let Some(n) = f(&name, s)
        {
            d = n.into_bytes();
        }
        out.start_file(&name, zip::write::SimpleFileOptions::default()).expect("start");
        out.write_all(&d).expect("write");
    }
    out.finish().expect("finish").into_inner()
}

fn part(bytes: &[u8], name: &str) -> String {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut s = String::new();
    zip.by_name(name).expect(name).read_to_string(&mut s).expect("read");
    s
}

fn resave(bytes: &[u8]) -> Vec<u8> {
    let p = deckcraft_pptx::import(bytes).expect("import");
    deckcraft_pptx::export(&p).expect("export")
}

const TRANSITIONAL_APP_REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/extended-properties";
const STRICT_APP_REL: &str = "http://purl.oclc.org/ooxml/officeDocument/relationships/extendedProperties";

fn app_xml(ns: &str, body: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Properties xmlns="{ns}" xmlns:vt="http://purl.oclc.org/ooxml/officeDocument/docPropsVTypes"><TotalTime>190</TotalTime><Application>Microsoft Office PowerPoint</Application><PresentationFormat>On-screen Show (4:3)</PresentationFormat><Slides>1</Slides>{body}<AppVersion>14.0000</AppVersion></Properties>"#
    )
}

/// The deck with `app` as docProps/app.xml, reached through a root relationship of type `rel_type`.
fn with_app(rel_type: &str, app: String) -> Vec<u8> {
    rewrite(&deck(), |name, s| match name {
        "_rels/.rels" => {
            assert!(s.contains(TRANSITIONAL_APP_REL), "the exporter's root rels name app.xml: {s}");
            Some(s.replace(TRANSITIONAL_APP_REL, rel_type))
        }
        "docProps/app.xml" => Some(app.clone()),
        _ => None,
    })
}

#[test]
fn strict_extended_properties_company_is_kept() {
    let src = with_app(STRICT_APP_REL, app_xml("http://purl.oclc.org/ooxml/officeDocument/extendedProperties", "<Company>Acme Shipping</Company>"));
    let p = deckcraft_pptx::import(&src).expect("import");
    assert_eq!(p.props.company, "Acme Shipping");
    let app = part(&resave(&src), "docProps/app.xml");
    assert!(app.contains("<Company>Acme Shipping</Company>"), "{app}");
}

#[test]
fn transitional_company_still_kept() {
    let src = with_app(
        TRANSITIONAL_APP_REL,
        app_xml("http://schemas.openxmlformats.org/officeDocument/2006/extended-properties", "<Company>Microsoft</Company>"),
    );
    let app = part(&resave(&src), "docProps/app.xml");
    assert!(app.contains("<Company>Microsoft</Company>"), "{app}");
}

#[test]
fn manager_and_hyperlink_base_are_kept() {
    for (rel, ns) in [
        (TRANSITIONAL_APP_REL, "http://schemas.openxmlformats.org/officeDocument/2006/extended-properties"),
        (STRICT_APP_REL, "http://purl.oclc.org/ooxml/officeDocument/extendedProperties"),
    ] {
        let src = with_app(
            rel,
            app_xml(
                ns,
                "<Manager>Antonio Vives &amp; Co</Manager><Company>Microsoft</Company><HyperlinkBase>http://example.com/base/</HyperlinkBase>",
            ),
        );
        let app = part(&resave(&src), "docProps/app.xml");
        assert!(app.contains("<Manager>Antonio Vives &amp; Co</Manager>"), "{rel}: {app}");
        assert!(app.contains("<HyperlinkBase>http://example.com/base/</HyperlinkBase>"), "{rel}: {app}");
        assert!(app.contains("<Company>Microsoft</Company>"), "{rel}: {app}");
        // CT_Properties sequence order: Manager < Company < HyperlinkBase.
        let (m, c, h) = (app.find("<Manager>").unwrap(), app.find("<Company>").unwrap(), app.find("<HyperlinkBase>").unwrap());
        assert!(m < c && c < h, "{app}");
    }
}

#[test]
fn unmodelled_core_fields_are_kept() {
    let extra = "<cp:lastPrinted>2011-11-15T21:13:05Z</cp:lastPrinted><dc:language>es-ES</dc:language>\
                 <cp:contentStatus>Ongoing</cp:contentStatus><cp:version>042017</cp:version>\
                 <dc:identifier>urn:example:deck-7</dc:identifier>";
    let src = rewrite(&deck(), |name, s| {
        (name == "docProps/core.xml").then(|| {
            assert!(s.contains("</cp:coreProperties>"), "{s}");
            s.replace("</cp:coreProperties>", &format!("{extra}</cp:coreProperties>"))
        })
    });
    let core = part(&resave(&src), "docProps/core.xml");
    for want in [
        "<cp:lastPrinted>2011-11-15T21:13:05Z</cp:lastPrinted>",
        "<dc:language>es-ES</dc:language>",
        "<cp:contentStatus>Ongoing</cp:contentStatus>",
        "<cp:version>042017</cp:version>",
        "<dc:identifier>urn:example:deck-7</dc:identifier>",
    ] {
        assert!(core.contains(want), "missing {want}: {core}");
    }
}

#[test]
fn absent_fields_are_not_written() {
    let out = resave(&deck());
    let core = part(&out, "docProps/core.xml");
    let app = part(&out, "docProps/app.xml");
    for tag in ["lastPrinted", "language", "contentStatus", "cp:version", "identifier"] {
        assert!(!core.contains(tag), "{tag}: {core}");
    }
    for tag in ["<Manager", "<HyperlinkBase", "<Company"] {
        assert!(!app.contains(tag), "{tag}: {app}");
    }
}
