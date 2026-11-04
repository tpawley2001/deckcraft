//! The common slide data's extension list (`p:cSld/p:extLst`, ECMA-376 Part 1 §19.3.1.16) survives
//! open -> save -> save on every slide-like part: slides, layouts, masters, notes slides, the notes
//! master and the handout master. PowerPoint stamps each with `p14:creationId` there.

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_model::{LayoutType, Master, TextBody, defaults};

const CREATION_URI: &str = "{BB962C8B-B14F-4D97-AF65-F5344CB8AC3E}";
const OTHER_URI: &str = "{0D6C3F2A-1B4E-4C8D-9A7F-5E2B1C0D9E8F}";

/// The slide-like parts under test and the creationId value injected into each.
const PARTS: [(&str, &str); 6] = [
    ("ppt/slides/slide1.xml", "400280672"),
    ("ppt/slideLayouts/slideLayout1.xml", "955580017"),
    ("ppt/slideMasters/slideMaster1.xml", "149508491"),
    ("ppt/notesSlides/notesSlide1.xml", "2569421580"),
    ("ppt/notesMasters/notesMaster1.xml", "1591572644"),
    ("ppt/handoutMasters/handoutMaster1.xml", "3817470384"),
];

fn deck() -> Vec<u8> {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let mut slide = defaults::new_slide(&mut p, layout).expect("slide");
    slide.notes = TextBody::from_text("Speaker notes");
    p.slides.push(Arc::new(slide));
    let theme = p.masters.first().map(|m| m.theme.clone()).unwrap_or_default();
    p.handout_master = Some(Arc::new(Master { name: "Handout Master".into(), theme, ..Default::default() }));
    deckcraft_pptx::export(&p).expect("export")
}

fn entries(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    (0..zip.len())
        .map(|i| {
            let mut e = zip.by_index(i).expect("entry");
            let mut d = vec![];
            e.read_to_end(&mut d).expect("read");
            (e.name().to_string(), d)
        })
        .collect()
}

fn pack(list: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default();
    for (n, d) in list {
        out.start_file(n.as_str(), opts).expect("start");
        out.write_all(d).expect("write");
    }
    out.finish().expect("finish").into_inner()
}

/// `p:cSld/p:extLst` as PowerPoint writes it: the creationId ext, then (for `other`) a second ext.
fn csld_ext(val: &str, other: bool) -> String {
    let mut s = format!(
        r#"<p:extLst><p:ext uri="{CREATION_URI}"><p14:creationId xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main" val="{val}"/></p:ext>"#
    );
    if other {
        s += &format!(r#"<p:ext uri="{OTHER_URI}"><x:marker xmlns:x="urn:example:csld-ext" v="kept"/></p:ext>"#);
    }
    s + "</p:extLst>"
}

/// The deck with each part's `p:cSld/p:extLst` set (and, on the slide, a second extension).
fn with_exts() -> Vec<u8> {
    let mut list = entries(&deck());
    for (part, val) in PARTS {
        let (_, d) = list.iter_mut().find(|(n, _)| n == part).unwrap_or_else(|| panic!("fixture deck has no {part}"));
        let x = String::from_utf8(d.clone()).expect("utf8");
        assert_eq!(x.matches("</p:cSld>").count(), 1, "{part}: {x}");
        assert!(!x.contains(CREATION_URI), "fixture assumes no creationId yet in {part}: {x}");
        let x = x.replacen("</p:cSld>", &format!("{}</p:cSld>", csld_ext(val, part.contains("slides/slide"))), 1);
        *d = x.into_bytes();
    }
    pack(&list)
}

fn part_of(bytes: &[u8], name: &str) -> String {
    entries(bytes).into_iter().find(|(n, _)| n == name).map(|(_, d)| String::from_utf8(d).expect("utf8")).unwrap_or_else(|| panic!("{name} missing"))
}

fn saved_twice(src: &[u8]) -> Vec<u8> {
    let once = deckcraft_pptx::export(&deckcraft_pptx::import(src).expect("import")).expect("export");
    deckcraft_pptx::export(&deckcraft_pptx::import(&once).expect("reimport")).expect("export again")
}

/// The text of the `p:cSld` element (from its start tag to its end tag).
fn csld(xml: &str) -> &str {
    let start = xml.find("<p:cSld").expect("p:cSld start");
    let end = xml.find("</p:cSld>").expect("p:cSld end");
    &xml[start..end + "</p:cSld>".len()]
}

#[test]
fn creation_id_kept_inside_csld_on_every_slide_like_part() {
    let out = saved_twice(&with_exts());
    for (part, val) in PARTS {
        let xml = part_of(&out, part);
        let c = csld(&xml);
        assert!(c.contains(CREATION_URI) && c.contains(&format!("val=\"{val}\"")), "{part}: creationId not in p:cSld: {xml}");
        assert_eq!(xml.matches(CREATION_URI).count(), 1, "{part}: exactly one creationId ext: {xml}");
        // extLst is the last child of p:cSld.
        let tail = &c[c.rfind("</p:extLst>").expect("extLst")..];
        assert_eq!(tail, "</p:extLst></p:cSld>", "{part}: p:extLst must be the last child of p:cSld: {c}");
    }
}

#[test]
fn other_csld_extensions_kept_in_order() {
    let out = saved_twice(&with_exts());
    let xml = part_of(&out, "ppt/slides/slide1.xml");
    let c = csld(&xml);
    let other = c.find(OTHER_URI).unwrap_or_else(|| panic!("second cSld ext lost: {xml}"));
    assert!(c.contains(r#"v="kept""#), "{c}");
    assert!(c.contains("urn:example:csld-ext"), "namespace of the kept ext: {c}");
    assert!(c.find(CREATION_URI).is_some() && other > 0, "{c}");
}

#[test]
fn slide_creation_id_is_modelled_from_csld() {
    let p = deckcraft_pptx::import(&with_exts()).expect("import");
    assert_eq!(p.slides[0].creation_id.as_deref(), Some("400280672"));
}

#[test]
fn old_root_position_moves_into_csld() {
    // Files saved by earlier builds carried the slide creationId in p:sld/p:extLst.
    let mut list = entries(&deck());
    let (_, d) = list.iter_mut().find(|(n, _)| n == "ppt/slides/slide1.xml").expect("slide1");
    let x = String::from_utf8(d.clone()).expect("utf8").replacen("</p:sld>", &format!("{}</p:sld>", csld_ext("777", false)), 1);
    *d = x.into_bytes();
    let src = pack(&list);
    assert_eq!(deckcraft_pptx::import(&src).expect("import").slides[0].creation_id.as_deref(), Some("777"));
    let xml = part_of(&saved_twice(&src), "ppt/slides/slide1.xml");
    assert!(csld(&xml).contains(r#"val="777""#), "{xml}");
    assert_eq!(xml.matches(CREATION_URI).count(), 1, "{xml}");
}

#[test]
fn no_ids_writes_no_csld_ext_list() {
    let out = saved_twice(&deck());
    for (part, _) in PARTS {
        let xml = part_of(&out, part);
        assert!(!csld(&xml).contains("<p:extLst"), "{part}: {xml}");
        assert!(!xml.contains("<p:extLst/>"), "{part}: {xml}");
    }
}
