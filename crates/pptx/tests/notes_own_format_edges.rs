//! A notes page's own `a:bodyPr` and `a:lstStyle` (ECMA-376 Part 1 §19.3.1.26, §21.1.2.1) stay on
//! the notes slide: the notes master's `p:notesStyle` is neither copied in nor replaced, an edit
//! of the notes text keeps them, and a notes body with formatting but no text is still dropped.

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_model::text::{LevelStyle, ParaProps, RunProps, TextBody};
use deckcraft_model::{LayoutType, Presentation, defaults};
use quick_xml::NsReader;
use quick_xml::events::Event;
use quick_xml::name::ResolveResult;

const P: &str = "http://schemas.openxmlformats.org/presentationml/2006/main";
const A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const NOTES: &str = "ppt/notesSlides/notesSlide1.xml";
const MASTER: &str = "ppt/notesMasters/notesMaster1.xml";

/// Every element as (namespace-qualified path, attributes).
type Els = Vec<(Vec<(String, String)>, Vec<(String, String)>)>;

fn parse(xml: &str) -> Els {
    let mut reader = NsReader::from_str(xml);
    let (mut path, mut out) = (Vec::new(), Vec::new());
    loop {
        let (ns, event) = reader.read_resolved_event().expect("well-formed XML");
        let start = matches!(event, Event::Start(_));
        match event {
            Event::Start(e) | Event::Empty(e) => {
                let uri = match ns {
                    ResolveResult::Bound(n) => String::from_utf8(n.as_ref().to_vec()).expect("namespace"),
                    _ => String::new(),
                };
                let name = String::from_utf8(e.local_name().as_ref().to_vec()).expect("name");
                let attrs = e
                    .attributes()
                    .map(|a| {
                        let a = a.expect("attribute");
                        (String::from_utf8(a.key.as_ref().to_vec()).expect("key"), String::from_utf8(a.value.to_vec()).expect("value"))
                    })
                    .collect();
                let mut here: Vec<(String, String)> = path.clone();
                here.push((uri, name));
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

/// The attributes of the elements whose path ends in `suffix`.
fn under(xml: &str, suffix: &[(&str, &str)]) -> Vec<Vec<(String, String)>> {
    parse(xml)
        .into_iter()
        .filter(|(p, _)| p.len() >= suffix.len() && p[p.len() - suffix.len()..].iter().zip(suffix).all(|((u, n), (su, sn))| u == su && n == sn))
        .map(|(_, a)| a)
        .collect()
}

fn one(xml: &str, suffix: &[(&str, &str)], key: &str) -> Option<String> {
    let found = under(xml, suffix);
    assert_eq!(found.len(), 1, "one {suffix:?}");
    found[0].iter().find(|(k, _)| k == key).map(|(_, v)| v.clone())
}

fn part(bytes: &[u8], name: &str) -> Option<String> {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut s = String::new();
    z.by_name(name).ok()?.read_to_string(&mut s).expect("UTF-8");
    Some(s)
}

fn replace_part(bytes: &[u8], name: &str, xml: &str) -> Vec<u8> {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..z.len() {
        let mut e = z.by_index(i).expect("entry");
        let n = e.name().to_owned();
        let mut b = Vec::new();
        e.read_to_end(&mut b).expect("read");
        if n == name {
            b = xml.as_bytes().to_vec();
        }
        out.start_file(n, zip::write::SimpleFileOptions::default()).expect("start");
        out.write_all(&b).expect("write");
    }
    out.finish().expect("finish").into_inner()
}

/// A one-slide deck whose notes master's level 1 is 27 pt in, 14 pt text.
fn master_styled_deck() -> Presentation {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let mut s = defaults::new_slide(&mut p, layout).expect("slide");
    s.notes = TextBody::from_text("speaker probe");
    p.slides.push(Arc::new(s));
    let bytes = deckcraft_pptx::export(&p).expect("export");
    let mut p = deckcraft_pptx::import(&bytes).expect("import");
    let nm = Arc::make_mut(p.notes_master.as_mut().expect("notes master"));
    nm.body_style.set(
        0,
        LevelStyle { para: ParaProps { margin_left: Some(27.0), ..Default::default() }, run: RunProps { size: Some(14.0), ..Default::default() } },
    );
    p
}

/// The deck with notesSlide1 replaced by a body placeholder carrying `body`, `style` and `paras`.
fn with_notes(body: &str, style: &str, paras: &str) -> Vec<u8> {
    let bytes = deckcraft_pptx::export(&master_styled_deck()).expect("export");
    let xml = format!(
        r#"<p:notes xmlns:p="{P}" xmlns:a="{A}"><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/><p:sp><p:nvSpPr><p:cNvPr id="3" name="Notes body"/><p:cNvSpPr/><p:nvPr><p:ph type="body" idx="1"/></p:nvPr></p:nvSpPr><p:spPr/><p:txBody><a:bodyPr {body}/><a:lstStyle>{style}</a:lstStyle>{paras}</p:txBody></p:sp></p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:notes>"#
    );
    parse(&xml);
    replace_part(&bytes, NOTES, &xml)
}

fn twice(bytes: &[u8]) -> Vec<u8> {
    let mut b = bytes.to_vec();
    for _ in 0..2 {
        b = deckcraft_pptx::export(&deckcraft_pptx::import(&b).expect("import")).expect("save");
    }
    b
}

const LOCAL: &str = r#"<a:lvl1pPr marL="127000" indent="-63500"><a:defRPr sz="2400" b="0"/></a:lvl1pPr>"#;
const TEXT: &str = "<a:p><a:r><a:t>speaker probe</a:t></a:r></a:p>";

#[test]
fn local_level_and_distinct_master_style_each_stay_on_their_own_part() {
    let b = twice(&with_notes("", LOCAL, TEXT));
    let notes = part(&b, NOTES).expect("notes slide");
    let master = part(&b, MASTER).expect("notes master");
    let lvl = [(P, "txBody"), (A, "lstStyle"), (A, "lvl1pPr")];
    assert_eq!(one(&notes, &lvl, "marL").as_deref(), Some("127000"));
    assert_eq!(one(&notes, &lvl, "indent").as_deref(), Some("-63500"));
    let def = [(P, "txBody"), (A, "lstStyle"), (A, "lvl1pPr"), (A, "defRPr")];
    assert_eq!(one(&notes, &def, "sz").as_deref(), Some("2400"));
    assert_eq!(one(&notes, &def, "b").as_deref(), Some("0"), "explicit false kept");
    assert_eq!(one(&notes, &def, "i"), None, "absence kept");
    // Only the level the page sets is local.
    assert!(under(&notes, &[(A, "lstStyle"), (A, "lvl2pPr")]).is_empty());
    // The master keeps its own, different level 1.
    assert_eq!(one(&master, &[(P, "notesStyle"), (A, "lvl1pPr")], "marL").as_deref(), Some("342900"));
    assert_eq!(one(&master, &[(P, "notesStyle"), (A, "lvl1pPr"), (A, "defRPr")], "sz").as_deref(), Some("1400"));
}

#[test]
fn plain_notes_do_not_take_the_master_style() {
    let b = twice(&with_notes("", "", TEXT));
    let notes = part(&b, NOTES).expect("notes slide");
    assert!(under(&notes, &[(P, "txBody"), (A, "lstStyle"), (A, "lvl1pPr")]).is_empty());
    let body = under(&notes, &[(P, "txBody"), (A, "bodyPr")]);
    assert_eq!(body.len(), 1);
    assert!(body[0].is_empty(), "no invented body properties: {:?}", body[0]);
    assert!(under(&notes, &[(A, "r"), (A, "rPr")]).is_empty());
}

#[test]
fn editing_the_notes_text_keeps_the_page_format() {
    let b = with_notes(r#"lIns="25400" anchor="ctr" numCol="2""#, LOCAL, TEXT);
    let mut p = deckcraft_pptx::import(&b).expect("import");
    let s = Arc::make_mut(&mut p.slides[0]);
    s.notes.paragraphs[0].runs[0].text = "edited probe".into();
    let out = twice(&deckcraft_pptx::export(&p).expect("save"));
    let notes = part(&out, NOTES).expect("notes slide");
    let body = [(P, "txBody"), (A, "bodyPr")];
    assert_eq!(one(&notes, &body, "lIns").as_deref(), Some("25400"));
    assert_eq!(one(&notes, &body, "anchor").as_deref(), Some("ctr"));
    assert_eq!(one(&notes, &body, "numCol").as_deref(), Some("2"));
    assert_eq!(one(&notes, &[(A, "lstStyle"), (A, "lvl1pPr")], "marL").as_deref(), Some("127000"));
}

#[test]
fn formatted_but_empty_notes_keep_their_notes_slide() {
    // An empty notes slide that was in the file stays on save (#2025).
    let b = twice(&with_notes(r#"numCol="2""#, LOCAL, "<a:p/>"));
    let notes = part(&b, NOTES).expect("an imported empty notes slide is kept");
    assert!(under(&notes, &[(A, "r")]).is_empty(), "no invented runs");
}
