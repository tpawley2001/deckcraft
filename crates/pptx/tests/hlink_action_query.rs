//! Action-setting hyperlinks keep PowerPoint's own query strings on .pptx save: a custom-show
//! link without "Show and return" stays without it, and a link to a slide of another
//! presentation keeps its slide title as PowerPoint writes it.

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_model::{LayoutType, defaults};

const SLIDE: &str = "ppt/slides/slide1.xml";
const SLIDE_RELS: &str = "ppt/slides/_rels/slide1.xml.rels";

fn blank_pptx() -> Vec<u8> {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let slide = defaults::new_slide(&mut p, layout).expect("slide");
    p.slides.push(Arc::new(slide));
    deckcraft_pptx::export(&p).expect("export")
}

/// A text box whose one run carries `hlink` (an `a:hlinkClick` element), plus extra slide rels.
fn with_link(hlink: &str, rels: &str) -> Vec<u8> {
    let shape = format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="900" name="Link"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="914400" y="914400"/><a:ext cx="4572000" cy="914400"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr><p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US">{hlink}</a:rPr><a:t>go</a:t></a:r></a:p></p:txBody></p:sp>"#
    );
    let src = blank_pptx();
    let mut zip = zip::ZipArchive::new(Cursor::new(&src[..])).expect("zip");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default();
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).expect("entry");
        let name = f.name().to_string();
        let mut data = vec![];
        f.read_to_end(&mut data).expect("read");
        if name == SLIDE {
            let xml = String::from_utf8(data).expect("slide xml");
            data = xml.replacen("</p:spTree>", &format!("{shape}</p:spTree>"), 1).into_bytes();
        } else if name == SLIDE_RELS {
            let xml = String::from_utf8(data).expect("rels xml");
            data = xml.replacen("</Relationships>", &format!("{rels}</Relationships>"), 1).into_bytes();
        }
        out.start_file(&name, opts).expect("start");
        out.write_all(&data).expect("write");
    }
    out.finish().expect("finish").into_inner()
}

fn part(bytes: &[u8], name: &str) -> String {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut f = zip.by_name(name).expect(name);
    let mut s = String::new();
    f.read_to_string(&mut s).expect("utf8");
    s
}

fn resave(src: &[u8]) -> Vec<u8> {
    deckcraft_pptx::export(&deckcraft_pptx::import(src).expect("import")).expect("export")
}

/// The XML-unescaped `action` attributes of every `a:hlinkClick` on slide 1.
fn actions(bytes: &[u8]) -> Vec<String> {
    let xml = part(bytes, SLIDE);
    xml.split("<a:hlinkClick ")
        .skip(1)
        .filter_map(|el| {
            let el = el.split('>').next()?;
            let start = el.find("action=\"")? + "action=\"".len();
            let end = el[start..].find('"')?;
            Some(el[start..start + end].replace("&amp;", "&").replace("&quot;", "\"").replace("&lt;", "<").replace("&gt;", ">"))
        })
        .collect()
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16)
        {
            out.push(v);
            i += 3;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8(out).expect("utf8")
}

const PRES_REL: &str = r#"<Relationship Id="rIdPres1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink" Target="other.pptx" TargetMode="External"/>"#;

#[test]
fn custom_show_link_without_return_stays_without_return() {
    // As PowerPoint writes a custom-show action with "Show and return" off (no `return` key).
    let src = with_link(r#"<a:hlinkClick r:id="" action="ppaction://customshow?id=0"/>"#, "");
    let out = resave(&src);
    assert_eq!(actions(&out), vec!["ppaction://customshow?id=0".to_string()]);
}

#[test]
fn custom_show_link_with_return_keeps_return() {
    let src = with_link(r#"<a:hlinkClick r:id="" action="ppaction://customshow?id=0&amp;return=true"/>"#, "");
    let out = resave(&src);
    assert_eq!(actions(&out), vec!["ppaction://customshow?id=0&return=true".to_string()]);
}

#[test]
fn custom_show_return_false_reads_as_no_return() {
    let src = with_link(r#"<a:hlinkClick r:id="" action="ppaction://customshow?id=0&amp;return=false"/>"#, "");
    let out = resave(&src);
    assert_eq!(actions(&out), vec!["ppaction://customshow?id=0".to_string()]);
}

#[test]
fn other_presentation_title_keeps_its_spaces_as_powerpoint_writes_them() {
    let src =
        with_link(r#"<a:hlinkClick r:id="rIdPres1" action="ppaction://hlinkpres?slideindex=2&amp;slidetitle=PowerPoint Presentation"/>"#, PRES_REL);
    let out = resave(&src);
    assert_eq!(actions(&out), vec!["ppaction://hlinkpres?slideindex=2&slidetitle=PowerPoint Presentation".to_string()]);
}

#[test]
fn other_presentation_title_with_query_characters_round_trips() {
    // Guard: a title holding `&`, `=` and `%` must not break the query; it reads back the same.
    let src =
        with_link(r#"<a:hlinkClick r:id="rIdPres1" action="ppaction://hlinkpres?slideindex=3&amp;slidetitle=Q%26A%20%3D%20100%25"/>"#, PRES_REL);
    let once = resave(&src);
    let twice = resave(&once);
    let a = actions(&once);
    assert_eq!(a.len(), 1, "{a:?}");
    assert_eq!(a, actions(&twice), "stable across saves");
    let q = a[0].strip_prefix("ppaction://hlinkpres?").expect("hlinkpres action");
    let parts: Vec<&str> = q.split('&').collect();
    assert_eq!(parts.len(), 2, "title must not add query keys: {q}");
    assert_eq!(parts[0], "slideindex=3");
    let title = parts[1].strip_prefix("slidetitle=").expect("slidetitle");
    assert_eq!(percent_decode(title), "Q&A = 100%");
}
