//! OpenDocument (.odp): effects started by clicking another shape (PowerPoint's "Trigger > On Click
//! of") are written as ODF interactive sequences (`presentation:node-type="interactive-sequence"`,
//! `smil:begin="<id>.click"`) and read back with their trigger.

use std::io::{Cursor, Read, Write};

use deckcraft_geom::Xfrm;
use deckcraft_model::anim::{AnimClass, AnimStart, Animation, TriggerEvent};
use deckcraft_model::{ColorRef, Fill, LayoutType, Presentation, Rgba, Shape, ShapeId, Slide, defaults};
use zip::write::SimpleFileOptions;

fn rect(p: &mut Presentation, name: &str, x: f64) -> Shape {
    let id = ShapeId(p.alloc_id().expect("id"));
    let mut s = Shape { id, name: name.into(), xfrm: Some(Xfrm { x, y: 100.0, w: 120.0, h: 80.0, ..Default::default() }), ..Default::default() };
    s.fill = Some(Fill::Solid { color: ColorRef::rgb(Rgba::rgb(0x2e, 0x6f, 0xd8)) });
    s
}

fn anim(shape: &Shape, class: AnimClass, effect: &str, start: AnimStart, trigger: Option<&Shape>) -> Animation {
    Animation { shape: shape.id, class, effect: effect.into(), start, duration_ms: 500, trigger: trigger.map(|t| t.id), ..Default::default() }
}

/// A (button), B, C. Main: C fades in on click. Trigger A, group 1: B fades in + C fades out with it.
/// Trigger A, group 2: B fades out.
fn deck(with_main: bool) -> Presentation {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let mut s: Slide = defaults::new_slide(&mut p, layout).expect("slide");
    let (a, b, c) = (rect(&mut p, "A", 40.0), rect(&mut p, "B", 220.0), rect(&mut p, "C", 400.0));
    let mut list = Vec::new();
    if with_main {
        list.push(anim(&c, AnimClass::Entrance, "fade", AnimStart::OnClick, None));
    }
    list.push(anim(&b, AnimClass::Entrance, "fade", AnimStart::OnClick, Some(&a)));
    list.push(anim(&c, AnimClass::Exit, "fadeOut", AnimStart::WithPrevious, Some(&a)));
    list.push(anim(&b, AnimClass::Exit, "fadeOut", AnimStart::OnClick, Some(&a)));
    s.animations = list;
    s.shapes = vec![a, b, c];
    p.slides.push(s.into());
    p
}

fn name_of(s: &Slide, id: Option<ShapeId>) -> Option<String> {
    let id = id?;
    s.shapes.iter().find(|sh| sh.id == id).map(|sh| sh.name.clone())
}

type Row = (Option<String>, AnimClass, String, AnimStart, Option<String>, TriggerEvent);

fn rows(s: &Slide) -> Vec<Row> {
    s.animations.iter().map(|a| (name_of(s, Some(a.shape)), a.class, a.effect.clone(), a.start, name_of(s, a.trigger), a.trigger_event)).collect()
}

fn row(shape: &str, class: AnimClass, effect: &str, start: AnimStart, trigger: Option<&str>) -> Row {
    (Some(shape.into()), class, effect.into(), start, trigger.map(Into::into), TriggerEvent::Click)
}

fn round_trip(p: &Presentation) -> Slide {
    let bytes = deckcraft_pptx::odp_write::export_odp(p).expect("export");
    let back = deckcraft_pptx::import_odp(&bytes).expect("import");
    (*back.slides[0]).clone()
}

fn content_xml(p: &Presentation) -> String {
    let bytes = deckcraft_pptx::odp_write::export_odp(p).expect("export");
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut s = String::new();
    zip.by_name("content.xml").expect("content.xml").read_to_string(&mut s).expect("read");
    s
}

#[test]
fn triggered_effects_survive_odp() {
    let s = round_trip(&deck(true));
    let want = vec![
        row("C", AnimClass::Entrance, "fade", AnimStart::OnClick, None),
        row("B", AnimClass::Entrance, "fade", AnimStart::OnClick, Some("A")),
        row("C", AnimClass::Exit, "fadeOut", AnimStart::WithPrevious, Some("A")),
        row("B", AnimClass::Exit, "fadeOut", AnimStart::OnClick, Some("A")),
    ];
    assert_eq!(rows(&s), want);
}

#[test]
fn writer_emits_interactive_sequence_with_click_begin() {
    let p = deck(true);
    let a = p.slides[0].shapes[0].id.0;
    let xml = content_xml(&p);
    assert_eq!(xml.matches("presentation:node-type=\"interactive-sequence\"").count(), 2, "one seq per click group");
    assert_eq!(xml.matches(&format!("smil:begin=\"shape{a}.click\"")).count(), 2);
    assert!(xml.contains(&format!("draw:id=\"shape{a}\"")), "the trigger shape needs an id");
    let main = xml.find("main-sequence").expect("main sequence");
    let inter = xml.find("interactive-sequence").expect("interactive sequence");
    assert!(main < inter, "interactive sequences follow the main sequence");
}

#[test]
fn only_triggered_effects_still_written() {
    let s = round_trip(&deck(false));
    let want = vec![
        row("B", AnimClass::Entrance, "fade", AnimStart::OnClick, Some("A")),
        row("C", AnimClass::Exit, "fadeOut", AnimStart::WithPrevious, Some("A")),
        row("B", AnimClass::Exit, "fadeOut", AnimStart::OnClick, Some("A")),
    ];
    assert_eq!(rows(&s), want);
}

const NS: &str = r##"xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:style="urn:oasis:names:tc:opendocument:xmlns:style:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" xmlns:draw="urn:oasis:names:tc:opendocument:xmlns:drawing:1.0" xmlns:fo="urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0" xmlns:svg="urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0" xmlns:presentation="urn:oasis:names:tc:opendocument:xmlns:presentation:1.0" xmlns:xlink="http://www.w3.org/1999/xlink" xmlns:smil="urn:oasis:names:tc:opendocument:xmlns:smil-compatible:1.0" xmlns:anim="urn:oasis:names:tc:opendocument:xmlns:animation:1.0" xmlns:xml="http://www.w3.org/XML/1998/namespace""##;

/// A one-page package: a button `btn` and a box `box`; the box appears when the button is clicked
/// (trigger id `begin`).
fn hand_odp(begin: &str) -> Vec<u8> {
    let content = format!(
        r##"<?xml version="1.0"?><office:document-content {NS}><office:body><office:presentation>
<draw:page draw:name="One">
<draw:rect draw:name="Button" draw:id="btn" xml:id="btn" svg:x="1cm" svg:y="1cm" svg:width="3cm" svg:height="1cm"/>
<draw:rect draw:name="Box" draw:id="box" xml:id="box" svg:x="6cm" svg:y="1cm" svg:width="3cm" svg:height="3cm"/>
<anim:par presentation:node-type="timing-root">
<anim:seq presentation:node-type="interactive-sequence" smil:begin="{begin}" smil:end="{begin}">
<anim:par smil:begin="0s" smil:fill="hold"><anim:par smil:begin="0s" smil:fill="hold">
<anim:par smil:begin="0s" smil:fill="hold" presentation:node-type="on-click" presentation:preset-class="entrance" presentation:preset-id="ooo-entrance-appear">
<anim:set smil:begin="0s" smil:dur="0.001s" smil:fill="hold" smil:targetElement="box" smil:attributeName="visibility" smil:to="visible"/>
</anim:par></anim:par></anim:par>
</anim:seq>
</anim:par>
</draw:page>
</office:presentation></office:body></office:document-content>"##
    );
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let stored = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for (name, data) in [("mimetype", b"application/vnd.oasis.opendocument.presentation".as_slice()), ("content.xml", content.as_bytes())] {
        z.start_file(name, stored).expect("start");
        z.write_all(data).expect("write");
    }
    z.finish().expect("finish").into_inner()
}

#[test]
fn hand_written_interactive_sequence_opens() {
    let p = deckcraft_pptx::import_odp(&hand_odp("btn.click")).expect("import");
    let s = &p.slides[0];
    assert_eq!(rows(s), vec![row("Box", AnimClass::Entrance, "appear", AnimStart::OnClick, Some("Button"))]);
}

#[test]
fn unknown_trigger_id_is_skipped() {
    for begin in ["nosuch.click", "btn.begin", "", "btn"] {
        let p = deckcraft_pptx::import_odp(&hand_odp(begin)).expect("import");
        assert!(p.slides[0].animations.is_empty(), "{begin}: {:?}", p.slides[0].animations);
    }
}
