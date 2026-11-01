//! Action settings DeckCraft didn't model (Run macro, link to another presentation's slide, OLE
//! verb, No action with a highlight) survive open and save with PowerPoint's attribute values.

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_geom::Xfrm;
use deckcraft_model::{LayoutType, Shape, ShapeId, defaults};

fn deck() -> Vec<u8> {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let mut slide = defaults::new_slide(&mut p, layout).expect("slide");
    for (i, name) in ["Macro", "Pres", "Ole", "Nothing"].iter().enumerate() {
        let id = ShapeId(p.alloc_id().expect("id"));
        slide.shapes.push(Shape {
            id,
            name: (*name).into(),
            xfrm: Some(Xfrm::new(50.0 + 120.0 * i as f64, 100.0, 100.0, 60.0)),
            ..Default::default()
        });
    }
    p.slides.push(Arc::new(slide));
    deckcraft_pptx::export(&p).expect("export")
}

fn rewrite(bytes: &[u8], f: impl Fn(&str, String) -> String) -> Vec<u8> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..zip.len() {
        let mut e = zip.by_index(i).expect("entry");
        let name = e.name().to_string();
        let mut d = vec![];
        e.read_to_end(&mut d).expect("read");
        if name == "ppt/slides/slide1.xml" || name == "ppt/slides/_rels/slide1.xml.rels" {
            d = f(&name, String::from_utf8(d).unwrap()).into_bytes();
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

/// Put `link` inside the `p:cNvPr` of the shape called `name`.
fn link_shape(xml: &str, name: &str, link: &str) -> String {
    let at = xml.find(&format!("name=\"{name}\"")).expect("shape");
    let end = at + xml[at..].find('>').unwrap();
    if xml[..end].ends_with('/') {
        format!("{}>{link}</p:cNvPr>{}", &xml[..end - 1], &xml[end + 1..])
    } else {
        format!("{}>{link}{}", &xml[..end], &xml[end + 1..])
    }
}

fn with_actions() -> Vec<u8> {
    rewrite(&deck(), |name, s| {
        if name.ends_with(".rels") {
            return s.replacen(
                "</Relationships>",
                r#"<Relationship Id="rIdPres" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink" Target="Other%20Deck.pptx" TargetMode="External"/></Relationships>"#,
                1,
            );
        }
        let s = link_shape(&s, "Macro", r#"<a:hlinkClick r:id="" action="ppaction://macro?name=CheckAnswer"/>"#);
        let s = link_shape(&s, "Pres", r#"<a:hlinkClick r:id="rIdPres" action="ppaction://hlinkpres?slideindex=3&amp;slidetitle=Intro"/>"#);
        let s = link_shape(&s, "Ole", r#"<a:hlinkClick r:id="" action="ppaction://ole?verb=0"/>"#);
        link_shape(&s, "Nothing", r#"<a:hlinkClick r:id="" action="ppaction://noaction" highlightClick="1"/>"#)
    })
}

fn saved() -> Vec<u8> {
    let p = deckcraft_pptx::import(&with_actions()).expect("import");
    let once = deckcraft_pptx::export(&p).expect("export");
    deckcraft_pptx::export(&deckcraft_pptx::import(&once).expect("reimport")).expect("export again")
}

#[test]
fn run_macro_is_kept() {
    assert!(part(&saved(), "ppt/slides/slide1.xml").contains(r#"action="ppaction://macro?name=CheckAnswer""#));
}

#[test]
fn link_to_another_presentation_slide_is_kept() {
    let out = saved();
    let xml = part(&out, "ppt/slides/slide1.xml");
    assert!(xml.contains(r#"action="ppaction://hlinkpres?slideindex=3&amp;slidetitle=Intro""#), "{xml}");
    let rels = part(&out, "ppt/slides/_rels/slide1.xml.rels");
    assert!(rels.contains("Other%20Deck.pptx") && rels.contains("TargetMode=\"External\""), "{rels}");
}

#[test]
fn ole_verb_and_no_action_are_kept() {
    let xml = part(&saved(), "ppt/slides/slide1.xml");
    assert!(xml.contains(r#"action="ppaction://ole?verb=0""#), "{xml}");
    let at = xml.find("ppaction://noaction").expect("noaction kept");
    let tag_start = xml[..at].rfind('<').unwrap();
    let tag = &xml[tag_start..tag_start + xml[tag_start..].find('>').unwrap()];
    assert!(tag.contains("highlightClick=\"1\""), "{tag}");
}
