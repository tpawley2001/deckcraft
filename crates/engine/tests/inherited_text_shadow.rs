//! Format Shape > Text Options: a text shadow the text styles give (here the layout placeholder's
//! `a:lstStyle` `a:lvl1pPr` `a:defRPr`) can be turned off or replaced on the slide's text, and the
//! "off" survives a .pptx round trip as an empty `a:effectLst` in the run's `a:rPr`
//! (ECMA-376 Part 1 §21.1.2.3.9, §20.1.8.26).

use std::io::{Cursor, Read};
use std::sync::Arc;

use deckcraft_engine::Session;
use deckcraft_model::text::{RunProps, TextBody};
use deckcraft_model::{Presentation, ShapeId, resolve, style::Shadow};
use serde_json::json;

fn style_shadow() -> Shadow {
    Shadow {
        color: deckcraft_model::ColorRef::scheme(deckcraft_color::SchemeSlot::Dk1),
        blur: 4.0,
        dist: 3.0,
        dir: 90.0,
        inner: false,
        sx: 1.0,
        sy: 1.0,
        kx: 0.0,
        ky: 0.0,
        align: String::new(),
        rotate_with_shape: false,
    }
}

/// A new deck whose first slide placeholder holds "Quote" with no local run props, and whose
/// layout placeholder gives level 1 a shadow when `inherited`. Returns the placeholder's id,
/// selected.
fn session(inherited: bool) -> (Session, ShapeId) {
    let mut s = Session::with_new();
    let id = s
        .edit(|doc, _| {
            let slide = Arc::make_mut(&mut doc.slides[0]);
            let layout_id = slide.layout;
            let sh = slide.shapes.iter_mut().find(|s| s.ph.is_some()).expect("a placeholder on the new slide");
            sh.text = Some(TextBody::from_text("Quote"));
            let ph = sh.ph.clone().expect("placeholder");
            let id = sh.id;
            if inherited {
                let master = doc.masters.iter_mut().find(|m| m.layouts.iter().any(|l| l.id == layout_id)).expect("master");
                let master = Arc::make_mut(master);
                let layout = master.layouts.iter_mut().find(|l| l.id == layout_id).expect("layout");
                let at = layout
                    .shapes
                    .iter()
                    .position(|l| l.ph.as_ref().is_some_and(|p| p.kind == ph.kind && p.idx == ph.idx))
                    .or_else(|| layout.shapes.iter().position(|l| l.ph.as_ref().is_some_and(|p| p.kind == ph.kind)))
                    .expect("matching layout placeholder");
                let lsh = layout.shapes.get_mut(at).expect("matching layout placeholder");
                let body = lsh.text.get_or_insert_with(TextBody::default);
                let mut lvl = body.list_style.level(0).cloned().unwrap_or_default();
                lvl.run.shadow = Some(style_shadow());
                body.list_style.set(0, lvl);
            }
            Ok(id)
        })
        .expect("setup");
    s.execute("edit.select", &json!({"ids": [id.0]})).expect("select");
    (s, id)
}

/// The resolved props of the first run of shape `id` on slide 1.
fn effective(p: &Presentation, id: ShapeId) -> RunProps {
    let slide = &p.slides[0];
    let sh = slide.shapes.iter().find(|s| s.id == id).expect("shape");
    let para = &sh.text.as_ref().expect("text").paragraphs[0];
    let ctx = resolve::Ctx::for_slide(p, slide).expect("ctx");
    resolve::run(&ctx, sh, para, &para.runs[0].props)
}

fn effective_in(s: &Session, id: ShapeId) -> RunProps {
    effective(&s.doc().expect("doc").doc, id)
}

fn slide_xml(bytes: &[u8]) -> String {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut x = String::new();
    zip.by_name("ppt/slides/slide1.xml").expect("slide1").read_to_string(&mut x).expect("read");
    x
}

/// The `a:rPr` elements of `xml` (self-closing ones included), each as written.
fn run_props(xml: &str) -> Vec<&str> {
    let mut out = vec![];
    let mut rest = xml;
    while let Some(i) = rest.find("<a:rPr") {
        let tail = &rest[i..];
        let open_end = tail.find('>').expect("tag end");
        let end = if tail[..open_end].ends_with('/') { open_end + 1 } else { tail.find("</a:rPr>").map_or(open_end + 1, |e| e + "</a:rPr>".len()) };
        out.push(&tail[..end]);
        rest = &tail[end..];
    }
    out
}

fn has_empty_effect_list(rpr: &str) -> bool {
    rpr.contains("<a:effectLst/>") || rpr.contains("<a:effectLst></a:effectLst>")
}

fn save(s: &Session) -> Vec<u8> {
    deckcraft_pptx::export(&s.doc().expect("doc").doc).expect("export")
}

#[test]
fn an_inherited_text_shadow_turns_off() {
    let (mut s, id) = session(true);
    assert!(effective_in(&s, id).shadow.is_some(), "the layout's shadow reaches the run");
    s.execute("format.textShadow", &json!({"on": false})).expect("off");
    assert!(effective_in(&s, id).shadow.is_none());
    assert_eq!(s.execute("format.state", &json!({})).expect("state")["textShadow"], false);
}

#[test]
fn the_off_state_survives_save_and_reopen() {
    let (mut s, id) = session(true);
    s.execute("format.textShadow", &json!({"on": false})).expect("off");
    let bytes = save(&s);
    let xml = slide_xml(&bytes);
    assert!(run_props(&xml).iter().any(|r| has_empty_effect_list(r)), "an empty effect list on the run: {xml}");
    let reopened = deckcraft_pptx::import(&bytes).expect("import");
    assert!(effective(&reopened, id).shadow.is_none(), "the shadow stays off after reopening");
}

#[test]
fn turning_it_back_on_sets_a_local_shadow() {
    let (mut s, id) = session(true);
    s.execute("format.textShadow", &json!({"on": false})).expect("off");
    s.execute("format.textShadow", &json!({"on": true})).expect("on");
    let shadow = effective_in(&s, id).shadow.expect("a shadow again");
    assert_ne!(shadow, style_shadow(), "the default text shadow, not the style's");
}

#[test]
fn the_toggle_follows_the_effective_shadow() {
    let (mut s, id) = session(true);
    assert_eq!(s.execute("format.state", &json!({})).expect("state")["textShadow"], true);
    s.execute("format.textShadow", &json!({})).expect("toggle");
    assert!(effective_in(&s, id).shadow.is_none(), "an inherited shadow reads as on, so the toggle turns it off");
}

#[test]
fn plain_text_toggles_without_leaving_an_effect_list() {
    let (mut s, id) = session(false);
    assert!(effective_in(&s, id).shadow.is_none());
    s.execute("format.textShadow", &json!({})).expect("toggle on");
    assert!(effective_in(&s, id).shadow.is_some());
    s.execute("format.textShadow", &json!({})).expect("toggle off");
    assert!(effective_in(&s, id).shadow.is_none());
    let xml = slide_xml(&save(&s));
    assert!(xml.contains("Quote"), "the run is written: {xml}");
    assert!(run_props(&xml).iter().all(|r| !r.contains("effectLst")), "nothing to override, so no effect list: {xml}");
}
