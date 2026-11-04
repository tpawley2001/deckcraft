//! Synthetic effect containers: retention only, with effect edits taking precedence.
use std::collections::BTreeMap;
use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_model::{EffectGraphSource, LayoutType, Presentation, Shape, defaults, style::Effects};
use quick_xml::{NsReader, events::Event, name::ResolveResult};

const A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const P: &str = "http://schemas.openxmlformats.org/presentationml/2006/main";
const SLIDE: &str = "ppt/slides/slide1.xml";
const GRAPH: &str = r#"<g:effectDag name="root &amp; branches" type="sib"><g:cont type="tree" name="first"><g:effect ref="fillLine"/><g:outerShdw dist="38100" dir="2700000" sx="75000" ky="120000" rotWithShape="0"><g:srgbClr val="123456"><g:alpha val="23000"/></g:srgbClr></g:outerShdw></g:cont><g:cont type="tree" name="second"><g:effect ref="first"/><g:innerShdw blurRad="25400" dist="12700" dir="5400000"><g:schemeClr val="accent2"><g:lumMod val="75000"/></g:schemeClr></g:innerShdw></g:cont><g:effect ref="second"/></g:effectDag>"#;

fn base() -> Presentation {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap();
    let mut slide = defaults::new_slide(&mut p, layout).unwrap();
    slide.shapes = vec![Shape { id: deckcraft_model::ShapeId(2), ..Default::default() }];
    p.slides.push(Arc::new(slide));
    p
}

fn source(graph: &str) -> Vec<u8> {
    let bytes = deckcraft_pptx::export(&base()).unwrap();
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..zip.len() {
        let mut e = zip.by_index(i).unwrap();
        let name = e.name().to_string();
        let mut data = Vec::new();
        e.read_to_end(&mut data).unwrap();
        if name == SLIDE {
            data = format!(
                r#"<p:sld xmlns:p="{P}" xmlns:g="{A}" xmlns="{A}"><p:cSld><p:spTree><p:nvGrpSpPr/><p:grpSpPr/><p:sp><p:nvSpPr><p:cNvPr id="2" name="graph"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>{graph}</p:spPr></p:sp><p:sp><p:nvSpPr><p:cNvPr id="3" name="list"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><g:effectLst/></p:spPr></p:sp></p:spTree></p:cSld></p:sld>"#
            ).into_bytes();
        }
        out.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        out.write_all(&data).unwrap();
    }
    out.finish().unwrap().into_inner()
}

fn slide_xml(p: &Presentation) -> String {
    let bytes = deckcraft_pptx::export(p).unwrap();
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut xml = String::new();
    zip.by_name(SLIDE).unwrap().read_to_string(&mut xml).unwrap();
    xml
}

// Compare all graph nodes/attributes in document order, with namespace-resolved paths.
// Assertions select the first shape's own spPr, excluding the neighbouring empty list.
type Node = (Vec<(String, String)>, BTreeMap<String, String>);
fn graph_nodes(xml: &str) -> Vec<Node> {
    let mut reader = NsReader::from_str(xml);
    let mut path = Vec::new();
    let mut result = Vec::new();
    loop {
        let (ns, event) = reader.read_resolved_event().unwrap();
        let start = matches!(event, Event::Start(_));
        match event {
            Event::Start(e) | Event::Empty(e) => {
                let ns = match ns {
                    ResolveResult::Bound(n) => String::from_utf8(n.as_ref().to_vec()).unwrap(),
                    ResolveResult::Unbound => String::new(),
                    ResolveResult::Unknown(_) => panic!("unbound element prefix"),
                };
                path.push((ns, String::from_utf8(e.local_name().as_ref().to_vec()).unwrap()));
                let mut attrs = BTreeMap::new();
                for a in e.attributes() {
                    let a = a.unwrap();
                    let (ns, local) = reader.resolver().resolve_attribute(a.key);
                    assert!(!matches!(ns, ResolveResult::Unknown(_)));
                    if a.key.as_ref() != b"xmlns" && a.key.prefix().is_none_or(|p| p.as_ref() != b"xmlns") {
                        let uri = match ns {
                            ResolveResult::Bound(n) => String::from_utf8(n.as_ref().to_vec()).unwrap(),
                            _ => String::new(),
                        };
                        attrs.insert(
                            format!("{uri}:{}", String::from_utf8_lossy(local.as_ref())),
                            a.normalized_value(quick_xml::XmlVersion::default()).unwrap().into_owned(),
                        );
                    }
                }
                if let Some(i) =
                    path.windows(2).position(|pair| pair[0] == (P.into(), "spPr".into()) && pair[1] == (A.into(), "effectDag".into())).map(|i| i + 1)
                {
                    result.push((path[i..].to_vec(), attrs));
                }
                if !start {
                    path.pop();
                }
            }
            Event::End(_) => {
                path.pop().unwrap();
            }
            Event::Eof => break,
            _ => {}
        }
    }
    assert!(path.is_empty());
    result
}

fn own_properties(xml: &str) -> deckcraft_pptx::XmlEl {
    deckcraft_pptx::parse_xml(xml.as_bytes()).unwrap().root.path(&["cSld", "spTree", "sp", "spPr"]).unwrap().clone()
}

#[test]
fn two_saves_and_json_keep_all_graph_attributes_and_colour_transforms() {
    let expected = graph_nodes(&format!(r#"<p:spPr xmlns:p="{P}" xmlns:g="{A}">{GRAPH}</p:spPr>"#));
    let mut bytes = source(GRAPH);
    for _ in 0..2 {
        let p = deckcraft_pptx::import(&bytes).unwrap();
        assert!(p.slides[0].shapes[0].effects.is_none(), "retention must not flatten shadows");
        let p: Presentation = serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
        let xml = slide_xml(&p);
        assert_eq!(graph_nodes(&xml), expected);
        let pr = own_properties(&xml);
        assert!(pr.child("effectLst").is_none());
        bytes = deckcraft_pptx::export(&p).unwrap();
    }
}

#[test]
fn geometry_position_and_text_edits_keep_graph_but_effect_edits_replace_it() {
    let mut p = deckcraft_pptx::import(&source(GRAPH)).unwrap();
    let expected = graph_nodes(&slide_xml(&p));
    let s = &mut Arc::make_mut(&mut p.slides[0]).shapes[0];
    s.xfrm = Some(deckcraft_geom::Xfrm::new(10.0, 20.0, 200.0, 100.0));
    s.geom = deckcraft_model::Geom::Preset { name: "ellipse".into(), adj: vec![] };
    s.text = Some(deckcraft_model::text::TextBody::from_text("Edited text"));
    assert_eq!(graph_nodes(&slide_xml(&p)), expected);
    Arc::make_mut(&mut p.slides[0]).shapes[0].effects = Some(Effects { soft_edge: Some(2.0), ..Default::default() });
    let xml = slide_xml(&p);
    assert!(graph_nodes(&xml).is_empty());
    let pr = own_properties(&xml);
    assert_eq!(pr.path(&["effectLst", "softEdge"]).unwrap().attr("rad"), Some("25400"));
    // An explicit clear is an empty list, and also supersedes the graph.
    Arc::make_mut(&mut p.slides[0]).shapes[0].effects = Some(Effects::default());
    let pr = own_properties(&slide_xml(&p));
    assert!(pr.child("effectDag").is_none());
    assert_eq!(pr.child("effectLst").unwrap().elements().count(), 0);
}

#[test]
fn relationship_attributes_are_rejected_including_aliases() {
    for ns in ["http://schemas.openxmlformats.org/officeDocument/2006/relationships", "http://purl.oclc.org/ooxml/officeDocument/relationships"] {
        let graph = format!(r#"<g:effectDag xmlns:link="{ns}"><g:cont><g:effect link:embed="rId1"/></g:cont></g:effectDag>"#);
        let p = deckcraft_pptx::import(&source(&graph)).unwrap();
        assert!(p.slides[0].shapes[0].effect_graph_source.is_none());
        assert!(graph_nodes(&slide_xml(&p)).is_empty());
    }
}

#[test]
fn native_fragments_must_be_bounded_well_formed_and_self_contained() {
    let mut invalid = vec![
        format!(r#"<a:effectDag xmlns:a="{A}"><a:cont></a:effectDag>"#),
        format!(r#"<a:effectDag xmlns:a="{A}"/><a:effectDag xmlns:a="{A}"/>"#),
        format!(r#"<a:effectDag xmlns:a="{A}"><missing:cont/></a:effectDag>"#),
        format!(r#"<a:effectDag xmlns:a="{A}" bad="&unknown;"/>"#),
        format!(r#"<!DOCTYPE x><a:effectDag xmlns:a="{A}"/>"#),
        format!(r#"<a:effectLst xmlns:a="{A}"/>"#),
    ];
    invalid.push(format!(r#"<a:effectDag xmlns:a="{A}">{}{}</a:effectDag>"#, "<a:cont>".repeat(257), "</a:cont>".repeat(257)));
    for xml in invalid {
        let mut p = base();
        Arc::make_mut(&mut p.slides[0]).shapes[0].effect_graph_source = Some(EffectGraphSource { xml, effects: None });
        assert!(graph_nodes(&slide_xml(&p)).is_empty());
    }
    // The part parser applies the same existing nesting bound to imported graphs.
    let deep = format!("<g:effectDag>{}{}{}</g:effectDag>", "<g:cont>".repeat(257), "<g:effect ref=\"fillLine\"/>", "</g:cont>".repeat(257));
    let p = deckcraft_pptx::import(&source(&deep)).unwrap();
    assert!(p.slides.iter().all(|slide| slide.shapes.iter().all(|s| s.effect_graph_source.is_none())));
}

#[test]
fn inherited_default_namespace_and_empty_graph_remain_valid() {
    let p = deckcraft_pptx::import(&source(r#"<effectDag name="empty"/>"#)).unwrap();
    let xml = slide_xml(&p);
    assert_eq!(graph_nodes(&xml).len(), 1);
    assert!(own_properties(&xml).child("effectLst").is_none());
}

#[test]
fn graph_and_separate_3d_properties_keep_the_schema_choice() {
    let authored = format!("{GRAPH}<g:sp3d><g:bevelT prst=\"circle\" w=\"12700\" h=\"25400\"/></g:sp3d>");
    let mut p = deckcraft_pptx::import(&source(&authored)).unwrap();
    let xml = slide_xml(&p);
    assert!(!graph_nodes(&xml).is_empty());
    let pr = own_properties(&xml);
    assert!(pr.child("effectLst").is_none());
    assert_eq!(pr.path(&["sp3d", "bevelT"]).unwrap().attr("h"), Some("25400"));
    // Removing previously modelled effects also invalidates the source.
    Arc::make_mut(&mut p.slides[0]).shapes[0].effects = None;
    let xml = slide_xml(&p);
    assert!(graph_nodes(&xml).is_empty());
    assert!(own_properties(&xml).child("sp3d").is_none());
}
