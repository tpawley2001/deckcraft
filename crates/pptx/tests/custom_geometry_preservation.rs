//! Synthetic ECMA-376 geometry: no application-produced documents.
use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_model::{Geom, LayoutType, Presentation, defaults};
use quick_xml::{NsReader, events::Event, name::ResolveResult};

const A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const SLIDE: &str = "ppt/slides/slide1.xml";
const GEOMETRY: &str = r#"<g:custGeom xmlns:g="http://schemas.openxmlformats.org/drawingml/2006/main"><g:avLst><g:gd name="adj" fmla="val 25000"/></g:avLst><g:gdLst><g:gd name="x1" fmla="*/ w adj 100000"/></g:gdLst><g:ahLst><g:ahXY gdRefX="adj" minX="0" maxX="50000"><g:pos x="x1" y="vc"/></g:ahXY><g:ahPolar gdRefAng="adj" minAng="0" maxAng="21600000" gdRefR="adj" minR="100" maxR="50000"><g:pos x="hc" y="vc"/></g:ahPolar></g:ahLst><g:cxnLst><g:cxn ang="5400000"><g:pos x="x1" y="vc"/></g:cxn></g:cxnLst><g:rect l="x1" t="t" r="r" b="b"/><g:pathLst><g:path w="100000" h="100000" fill="none" stroke="1" extrusionOk="0"><g:moveTo><g:pt x="0" y="0"/></g:moveTo><g:lnTo><g:pt x="x1" y="100000"/></g:lnTo><g:arcTo wR="20000" hR="10000" stAng="0" swAng="5400000"/><g:close/></g:path></g:pathLst></g:custGeom>"#;

fn part(bytes: &[u8], name: &str) -> String {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut xml = String::new();
    zip.by_name(name).unwrap().read_to_string(&mut xml).unwrap();
    xml
}

fn fixture(geometry: &str) -> Presentation {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap();
    let slide = defaults::new_slide(&mut p, layout).unwrap();
    p.slides.push(Arc::new(slide));
    let bytes = deckcraft_pptx::export(&p).unwrap();
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let shape = format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="42" name="geometry"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="100" y="200"/><a:ext cx="1270000" cy="1270000"/></a:xfrm>{geometry}<a:solidFill><a:srgbClr val="123456"/></a:solidFill></p:spPr></p:sp>"#
    );
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).unwrap();
        let name = entry.name().to_owned();
        let mut data = Vec::new();
        entry.read_to_end(&mut data).unwrap();
        if name == SLIDE {
            data = String::from_utf8(data).unwrap().replace("</p:spTree>", &format!("{shape}</p:spTree>")).into_bytes();
        }
        out.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        out.write_all(&data).unwrap();
    }
    deckcraft_pptx::import(&out.finish().unwrap().into_inner()).unwrap()
}

/// Return attributes of elements in the DrawingML namespace, resolving arbitrary prefixes.
fn attributes(xml: &str, local: &str) -> Vec<Vec<(String, String)>> {
    let mut reader = NsReader::from_str(xml);
    let mut found = Vec::new();
    loop {
        let (ns, event) = reader.read_resolved_event().unwrap();
        match event {
            Event::Start(e) | Event::Empty(e)
                if matches!(ns, ResolveResult::Bound(n) if n.as_ref() == A.as_bytes()) && e.local_name().as_ref() == local.as_bytes() =>
            {
                found.push(
                    e.attributes()
                        .map(|a| {
                            let a = a.unwrap();
                            (
                                String::from_utf8(a.key.as_ref().to_vec()).unwrap(),
                                a.normalized_value(quick_xml::XmlVersion::default()).unwrap().into_owned(),
                            )
                        })
                        .filter(|(k, _)| !k.starts_with("xmlns"))
                        .collect(),
                );
            }
            Event::Eof => break,
            _ => {}
        }
    }
    found
}

#[test]
fn symbolic_geometry_survives_resize_rotation_and_json() {
    let mut p = fixture(GEOMETRY);
    let original = p.slides[0].shapes[0].custom_geometry_source.clone();
    let shape = &mut Arc::make_mut(&mut p.slides[0]).shapes[0];
    let xfrm = shape.xfrm.as_mut().unwrap();
    xfrm.w *= 2.0;
    xfrm.h *= 3.0;
    xfrm.rot = 37.0;
    p = serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
    assert_eq!(p.slides[0].shapes[0].custom_geometry_source, original);
    for _ in 0..2 {
        let bytes = deckcraft_pptx::export(&p).unwrap();
        let xml = part(&bytes, SLIDE);
        for local in ["avLst", "gd", "ahXY", "ahPolar", "pos", "arcTo", "path", "rect", "cxn"] {
            assert_eq!(attributes(&xml, local), attributes(GEOMETRY, local), "{local}");
        }
        p = deckcraft_pptx::import(&bytes).unwrap();
        assert_eq!(p.slides[0].shapes.len(), 1);
        assert_eq!(p.slides[0].shapes[0].name, "geometry");
        assert_eq!(attributes(&xml, "srgbClr"), vec![vec![("val".into(), "123456".into())]]);
    }
}

#[test]
fn geometry_edits_discard_stale_formulas_and_handles() {
    for edit in 0..4 {
        let mut p = fixture(GEOMETRY);
        let shape = &mut Arc::make_mut(&mut p.slides[0]).shapes[0];
        if let Geom::Custom { paths, text_rect, sites } = &mut shape.geom {
            match edit {
                0 => paths[0].d = "M 0 0 L 123 456 Z".into(),
                1 => *text_rect = Some([0.1, 0.2, 0.8, 0.9]),
                2 => sites[0].x = 0.75,
                _ => shape.geom = Geom::preset("ellipse"),
            }
        }
        for _ in 0..2 {
            let bytes = deckcraft_pptx::export(&p).unwrap();
            let xml = part(&bytes, SLIDE);
            assert!(attributes(&xml, "ahXY").is_empty());
            assert!(attributes(&xml, "ahPolar").is_empty());
            assert!(attributes(&xml, "gd").is_empty());
            if edit == 0 {
                assert_eq!(attributes(&xml, "pt").last().unwrap(), &vec![("x".into(), "123".into()), ("y".into(), "456".into())]);
            }
            p = deckcraft_pptx::import(&bytes).unwrap();
            assert_eq!(p.slides[0].shapes.len(), 1);
        }
    }
}

#[test]
fn optional_handle_attributes_remain_absent() {
    let geometry = GEOMETRY.replace(" gdRefX=\"adj\" minX=\"0\" maxX=\"50000\"", "");
    let mut p = fixture(&geometry);
    for _ in 0..2 {
        let bytes = deckcraft_pptx::export(&p).unwrap();
        assert_eq!(attributes(&part(&bytes, SLIDE), "ahXY"), vec![vec![]]);
        p = deckcraft_pptx::import(&bytes).unwrap();
    }
}

#[test]
fn relationship_references_are_not_preserved() {
    let geometry = GEOMETRY
        .replace("<g:ahXY ", "<g:ahXY xmlns:link=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" link:id=\"external\" ");
    let mut p = fixture(&geometry);
    assert!(p.slides[0].shapes[0].custom_geometry_source.is_none());
    // Native data must also pass validation before export, even with a matching fingerprint.
    let shape = &mut Arc::make_mut(&mut p.slides[0]).shapes[0];
    shape.custom_geometry_source =
        Some(deckcraft_model::CustomGeometrySource { xml: geometry, fingerprint: deckcraft_model::geometry_fingerprint(&shape.geom).unwrap() });
    let xml = part(&deckcraft_pptx::export(&p).unwrap(), SLIDE);
    assert!(attributes(&xml, "ahXY").is_empty());
}
