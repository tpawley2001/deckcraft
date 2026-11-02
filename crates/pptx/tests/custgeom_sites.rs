//! Custom geometry (`a:custGeom`, ECMA-376 Part 1 §20.1.9.8) keeps its text rectangle (`a:rect`) and
//! connection sites (`a:cxnLst`): they are read through the guides, used for text layout and connector
//! glue, and written back.

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_model::{LayoutType, defaults};

const P: &str = "http://schemas.openxmlformats.org/presentationml/2006/main";
const A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";

fn deck() -> Vec<u8> {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let slide = defaults::new_slide(&mut p, layout).expect("slide");
    p.slides.push(Arc::new(slide));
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
    for (n, d) in list {
        out.start_file(n, zip::write::SimpleFileOptions::default()).expect("start");
        out.write_all(d).expect("write");
    }
    out.finish().expect("finish").into_inner()
}

/// A 2,000,000 x 1,000,000 EMU freeform (a plain rectangle path) with three sites and a text rect
/// starting at a quarter of the width.
fn freeform(with_extras: bool) -> String {
    let (cxn, rect) = if with_extras {
        (
            r#"<a:cxnLst><a:cxn ang="16200000"><a:pos x="hc" y="t"/></a:cxn><a:cxn ang="0"><a:pos x="r" y="vc"/></a:cxn><a:cxn ang="5400000"><a:pos x="q" y="b"/></a:cxn></a:cxnLst>"#,
            r#"<a:rect l="q" t="t" r="r" b="b"/>"#,
        )
    } else {
        ("<a:cxnLst/>", r#"<a:rect l="l" t="t" r="r" b="b"/>"#)
    };
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="10" name="Freeform 9"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="1000000" y="1000000"/><a:ext cx="2000000" cy="1000000"/></a:xfrm><a:custGeom><a:avLst/><a:gdLst><a:gd name="q" fmla="*/ w 1 4"/></a:gdLst><a:ahLst/>{cxn}{rect}<a:pathLst><a:path w="2000000" h="1000000"><a:moveTo><a:pt x="0" y="0"/></a:moveTo><a:lnTo><a:pt x="2000000" y="0"/></a:lnTo><a:lnTo><a:pt x="2000000" y="1000000"/></a:lnTo><a:lnTo><a:pt x="0" y="1000000"/></a:lnTo><a:close/></a:path></a:pathLst></a:custGeom></p:spPr><p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US"/><a:t>Text</a:t></a:r></a:p></p:txBody></p:sp>"#
    )
}

/// A straight connector glued from the freeform's site 2 to nothing.
const CONNECTOR: &str = r#"<p:cxnSp><p:nvCxnSpPr><p:cNvPr id="11" name="Straight Connector 10"/><p:cNvCxnSpPr><a:stCxn id="10" idx="2"/></p:cNvCxnSpPr><p:nvPr/></p:nvCxnSpPr><p:spPr><a:xfrm><a:off x="1500000" y="2000000"/><a:ext cx="1000000" cy="1000000"/></a:xfrm><a:prstGeom prst="line"><a:avLst/></a:prstGeom></p:spPr></p:cxnSp>"#;

fn with_shapes(extra: &str) -> Vec<u8> {
    let mut list = entries(&deck());
    for (n, d) in list.iter_mut() {
        if n == "ppt/slides/slide1.xml" {
            let s = String::from_utf8(d.clone()).unwrap();
            assert!(s.contains(P) && s.contains(A), "slide namespaces");
            *d = s.replacen("</p:spTree>", &format!("{extra}</p:spTree>"), 1).into_bytes();
        }
    }
    pack(&list)
}

fn saved_slide(bytes: &[u8]) -> String {
    let once = deckcraft_pptx::export(&deckcraft_pptx::import(bytes).expect("import")).expect("export");
    let out = deckcraft_pptx::export(&deckcraft_pptx::import(&once).expect("reimport")).expect("export again");
    entries(&out).into_iter().find(|(n, _)| n == "ppt/slides/slide1.xml").map(|(_, d)| String::from_utf8_lossy(&d).into_owned()).unwrap()
}

fn cust_geom(slide: &str) -> &str {
    let s = slide.find("<a:custGeom").expect("custGeom written");
    let e = slide[s..].find("</a:custGeom>").expect("custGeom closed");
    &slide[s..s + e]
}

fn attr<'a>(el: &'a str, name: &str) -> &'a str {
    let k = format!(" {name}=\"");
    let i = el.find(&k).unwrap_or_else(|| panic!("{name} in {el}")) + k.len();
    el[i..].split('"').next().unwrap()
}

#[test]
fn connection_sites_survive_two_saves() {
    let slide = saved_slide(&with_shapes(&freeform(true)));
    let cg = cust_geom(&slide);
    let sites: Vec<&str> = cg.match_indices("<a:cxn ").map(|(i, _)| &cg[i..]).collect();
    assert_eq!(sites.len(), 3, "{cg}");
    let want = [("16200000", "hc", "t"), ("0", "r", "vc"), ("5400000", "q", "b")];
    for (s, (ang, x, y)) in sites.iter().zip(want) {
        assert_eq!(attr(s, "ang"), ang, "{s}");
        let pos = &s[s.find("<a:pos").expect("pos")..];
        assert_eq!(attr(pos, "x"), x, "{s}");
        assert_eq!(attr(pos, "y"), y, "{s}");
    }
    // Preserve the numerical rendering contract as well as the original guide references.
    let p = import_saved_slide(&slide);
    let deckcraft_model::Geom::Custom { sites, .. } = &p.slides[0].shapes[0].geom else { panic!("custom geometry") };
    for (site, (ang, x, y)) in sites.iter().zip([(270.0, 1_000_000.0, 0.0), (0.0, 2_000_000.0, 500_000.0), (90.0, 500_000.0, 1_000_000.0)]) {
        assert_eq!((site.ang, site.x * 2_000_000.0, site.y * 1_000_000.0), (ang, x, y));
    }
}

fn import_saved_slide(slide: &str) -> deckcraft_model::Presentation {
    let mut list = entries(&deck());
    for (name, bytes) in &mut list {
        if name == "ppt/slides/slide1.xml" {
            *bytes = slide.as_bytes().to_vec();
        }
    }
    deckcraft_pptx::import(&pack(&list)).expect("import saved geometry")
}

#[test]
fn text_rectangle_survives_two_saves() {
    let slide = saved_slide(&with_shapes(&freeform(true)));
    let cg = cust_geom(&slide);
    let rect = &cg[cg.find("<a:rect ").expect("a:rect")..];
    let rect = &rect[..rect.find("/>").unwrap()];
    assert_eq!((attr(rect, "l"), attr(rect, "t"), attr(rect, "r"), attr(rect, "b")), ("q", "t", "r", "b"));
    let p = import_saved_slide(&slide);
    let deckcraft_model::Geom::Custom { text_rect: Some([l, t, r, b]), .. } = p.slides[0].shapes[0].geom else { panic!("text rectangle") };
    assert_eq!((l * 2_000_000.0, t * 1_000_000.0, r * 2_000_000.0, b * 1_000_000.0), (500_000.0, 0.0, 2_000_000.0, 1_000_000.0));
    // Schema order (CT_CustomGeometry2D): avLst, gdLst, ahLst, cxnLst, rect, pathLst.
    let order: Vec<usize> = ["<a:avLst", "<a:gdLst", "<a:ahLst", "<a:cxnLst", "<a:rect", "<a:pathLst"]
        .iter()
        .map(|t| cg.find(t).unwrap_or_else(|| panic!("{t} in {cg}")))
        .collect();
    assert!(order.windows(2).all(|w| w[0] < w[1]), "{cg}");
}

#[test]
fn freeform_without_sites_writes_whole_box_rect() {
    let slide = saved_slide(&with_shapes(&freeform(false)));
    let cg = cust_geom(&slide);
    assert!(!cg.contains("<a:cxn "), "{cg}");
    let rect = &cg[cg.find("<a:rect ").expect("a:rect")..];
    let rect = &rect[..rect.find("/>").unwrap()];
    assert_eq!((attr(rect, "l"), attr(rect, "t"), attr(rect, "r"), attr(rect, "b")), ("l", "t", "r", "b"));
}

#[test]
fn connector_keeps_its_site_index_on_a_freeform() {
    let slide = saved_slide(&with_shapes(&format!("{}{CONNECTOR}", freeform(true))));
    let st = &slide[slide.find("<a:stCxn ").expect("stCxn kept")..];
    assert_eq!(attr(st, "idx"), "2", "{st}");
}

// Worker: add the model/render cases from the spec table here (read fractions, render geometry text_rect
// and sites at w=200 h=100, connector resolving to (50,100), old native file without the fields).
