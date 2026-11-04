//! A Strict deck (ISO/IEC 29500 Strict namespaces, `http://purl.oclc.org/ooxml/...`) is saved as a
//! Transitional package: every XML fragment DeckCraft keeps word-for-word (presentation and show
//! property extensions, view properties, theme parts, slide 3-D scenes) must come back declaring
//! the Transitional namespace for its prefixes, not the Strict one it was read with.

use std::io::{Cursor, Read, Write};

use deckcraft_model::defaults;

/// Strict namespace -> Transitional namespace, for every namespace this deck uses.
const NS: [(&str, &str); 3] = [
    ("http://schemas.openxmlformats.org/drawingml/2006/main", "http://purl.oclc.org/ooxml/drawingml/main"),
    ("http://schemas.openxmlformats.org/presentationml/2006/main", "http://purl.oclc.org/ooxml/presentationml/main"),
    ("http://schemas.openxmlformats.org/officeDocument/2006/relationships", "http://purl.oclc.org/ooxml/officeDocument/relationships"),
];

const P14: &str = "http://schemas.microsoft.com/office/powerpoint/2010/main";

/// Show settings with the Office 2010 laser colour and media-controls extensions, and the
/// presentation-level image extensions, as PowerPoint writes them (namespace prefixes are bound
/// on the part root, which the Strict conversion rewrites).
fn pres_props() -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><p:presentationPr xmlns:a="{a}" xmlns:r="{r}" xmlns:p="{p}"><p:showPr showNarration="1"><p:sldAll/><p:penClr><a:srgbClr val="FF0000"/></p:penClr><p:extLst><p:ext uri="{{EC167BDD-8182-4AB7-AECC-EB403E3ABB37}}"><p14:laserClr xmlns:p14="{P14}"><a:srgbClr val="00FF00"/></p14:laserClr></p:ext><p:ext uri="{{2FDB2607-1784-4EEB-B798-7EB5836EED8A}}"><p14:showMediaCtrls xmlns:p14="{P14}" val="1"/></p:ext></p:extLst></p:showPr><p:extLst><p:ext uri="{{E76CE94A-603C-4142-B9EB-6D1370010A27}}"><p14:discardImageEditData xmlns:p14="{P14}" val="0"/></p:ext><p:ext uri="{{D31A062A-798A-4329-ABDD-BBA856620510}}"><p14:defaultImageDpi xmlns:p14="{P14}" val="220"/></p:ext></p:extLst></p:presentationPr>"#,
        a = NS[0].0,
        r = NS[2].0,
        p = NS[1].0,
    )
}

fn view_props() -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><p:viewPr xmlns:a="{a}" xmlns:r="{r}" xmlns:p="{p}"><p:normalViewPr><p:restoredLeft sz="15620"/><p:restoredTop sz="94660"/></p:normalViewPr><p:slideViewPr><p:cSldViewPr><p:cViewPr varScale="1"><p:scale><a:sx n="68" d="100"/><a:sy n="68" d="100"/></p:scale><p:origin x="-1440" y="-90"/></p:cViewPr><p:guideLst><p:guide orient="horz" pos="2160"/><p:guide pos="2880"/></p:guideLst></p:cSldViewPr></p:slideViewPr><p:notesTextViewPr><p:cViewPr><p:scale><a:sx n="100" d="100"/><a:sy n="100" d="100"/></p:scale><p:origin x="0" y="0"/></p:cViewPr></p:notesTextViewPr><p:gridSpacing cx="76200" cy="76200"/></p:viewPr>"#,
        a = NS[0].0,
        r = NS[2].0,
        p = NS[1].0,
    )
}

/// A 3-D scene and bevel on the first slide's first shape (kept word-for-word when not modelled).
const SCENE: &str = r#"<a:scene3d><a:camera prst="orthographicFront"/><a:lightRig rig="threePt" dir="t"/></a:scene3d><a:sp3d><a:bevelT w="63500" h="25400"/></a:sp3d>"#;

/// Rewrite Transitional namespace URIs (and relationship types) to their Strict forms.
fn strictify(s: &str) -> String {
    let mut s =
        s.replace("http://schemas.openxmlformats.org/officeDocument/2006/relationships/", "http://purl.oclc.org/ooxml/officeDocument/relationships/");
    for (t, st) in NS {
        s = s.replace(&format!("\"{t}\""), &format!("\"{st}\""));
    }
    s
}

/// A new deck rewritten as a Strict package, with the property parts above and a slide shape
/// carrying a 3-D scene.
fn strict_deck() -> Vec<u8> {
    let bytes = deckcraft_pptx::export(&defaults::new_presentation(None)).expect("export");
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let o = zip::write::SimpleFileOptions::default();
    for i in 0..z.len() {
        let mut f = z.by_index(i).expect("entry");
        let mut d = vec![];
        f.read_to_end(&mut d).expect("read");
        let name = f.name().to_string();
        let mut s = String::from_utf8(d.clone()).unwrap_or_default();
        if name == "ppt/presProps.xml" {
            s = pres_props();
        } else if name == "ppt/viewProps.xml" {
            s = view_props();
        } else if name == "ppt/slides/slide1.xml"
            && let Some(at) = s.find("</p:spPr>")
        {
            s.insert_str(at, SCENE);
        }
        if name.ends_with(".xml") || name.ends_with(".rels") {
            d = strictify(&s).into_bytes();
        }
        out.start_file(name, o).expect("start");
        out.write_all(&d).expect("write");
    }
    out.finish().expect("finish").into_inner()
}

type Zip = zip::ZipArchive<Cursor<Vec<u8>>>;

fn saved() -> Zip {
    let p = deckcraft_pptx::import(&strict_deck()).expect("import strict deck");
    zip::ZipArchive::new(Cursor::new(deckcraft_pptx::export(&p).expect("export"))).expect("zip")
}

fn text(z: &mut Zip, n: &str) -> String {
    let mut d = vec![];
    z.by_name(n).unwrap_or_else(|_| panic!("part {n} missing")).read_to_end(&mut d).expect("read");
    String::from_utf8(d).expect("utf8")
}

fn xml_parts(z: &Zip) -> Vec<String> {
    z.file_names().filter(|n| n.ends_with(".xml") || n.ends_with(".rels")).map(str::to_string).collect()
}

#[test]
fn the_strict_fixture_is_strict() {
    // Guard: the fixture really is Strict, and DeckCraft reads it.
    let mut z = zip::ZipArchive::new(Cursor::new(strict_deck())).expect("zip");
    assert!(text(&mut z, "ppt/presentation.xml").contains("http://purl.oclc.org/ooxml/presentationml/main"));
    assert!(text(&mut z, "ppt/presProps.xml").contains("showMediaCtrls"));
    let p = deckcraft_pptx::import(&strict_deck()).expect("import");
    assert!(!p.slides.is_empty());
}

#[test]
fn no_saved_part_declares_a_strict_namespace() {
    let mut z = saved();
    let mut leaks = vec![];
    for n in xml_parts(&z) {
        let s = text(&mut z, &n);
        for (i, _) in s.match_indices("purl.oclc.org/ooxml") {
            let from = s[..i].rfind('<').unwrap_or(0);
            leaks.push(format!("{n}: {}", &s[from..(i + 60).min(s.len())]));
        }
    }
    assert!(leaks.is_empty(), "Strict namespace URIs written into a Transitional package:\n{}", leaks.join("\n"));
}

#[test]
fn show_property_extensions_survive_in_the_transitional_namespace() {
    let mut z = saved();
    let s = text(&mut z, "ppt/presProps.xml");
    assert!(s.contains("{2FDB2607-1784-4EEB-B798-7EB5836EED8A}"), "media-controls extension kept: {s}");
    assert!(s.contains("showMediaCtrls"), "{s}");
    assert!(s.contains("p14:defaultImageDpi") && s.contains("val=\"220\""), "image dpi extension kept: {s}");
    // The `p` prefix of every kept extension list resolves to the Transitional namespace: no
    // element rebinds `p` (or `a`) anywhere in the part.
    assert!(!s.contains(&format!("xmlns:p=\"{}\"", NS[1].1)), "{s}");
    let rebinds = s.matches("xmlns:p=\"").count();
    assert_eq!(rebinds, 1, "only the root binds the p prefix: {s}");
}

#[test]
fn view_properties_survive_in_the_transitional_namespace() {
    let mut z = saved();
    let s = text(&mut z, "ppt/viewProps.xml");
    assert!(s.contains("<p:gridSpacing cx=\"76200\" cy=\"76200\""), "grid spacing kept: {s}");
    assert!(s.contains("<p:guide orient=\"horz\" pos=\"2160\""), "guides kept: {s}");
    assert!(!s.contains("purl.oclc.org"), "{s}");
}

#[test]
fn a_slide_3d_scene_is_kept_without_the_strict_namespace() {
    let mut z = saved();
    let s = text(&mut z, "ppt/slides/slide1.xml");
    assert!(s.contains("bevelT"), "the bevel survives: {s}");
    assert!(!s.contains("purl.oclc.org"), "{s}");
}

#[test]
fn a_transitional_deck_is_unchanged_by_the_namespace_mapping() {
    // Guard: the same kept fragments from a Transitional deck still round-trip.
    let bytes = deckcraft_pptx::export(&defaults::new_presentation(None)).expect("export");
    let p = deckcraft_pptx::import(&bytes).expect("import");
    let mut z = zip::ZipArchive::new(Cursor::new(deckcraft_pptx::export(&p).expect("export"))).expect("zip");
    for n in xml_parts(&z) {
        assert!(!text(&mut z, &n).contains("purl.oclc.org/ooxml"), "{n}");
    }
}
