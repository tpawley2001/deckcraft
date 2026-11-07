//! A notes page's own colour map (`p:clrMapOvr/a:overrideClrMapping`, ECMA-376 Part 1 §19.3.1.7),
//! background (`p:cSld/p:bg`, §19.3.1.1) and name (`p:cSld/@name`, §19.3.1.16) survive a .pptx
//! save and reopen; absent ones stay absent.

use deckcraft_model::style::{ColorRef, Fill};
use deckcraft_model::{Background, LayoutType, Presentation, defaults, text::TextBody};
use std::io::{Cursor, Read};
use std::sync::Arc;

fn deck(edit: impl Fn(&mut deckcraft_model::Slide)) -> Presentation {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let mut s = defaults::new_slide(&mut p, layout).expect("slide");
    s.notes = TextBody::from_text("speaker probe");
    edit(&mut s);
    p.slides.push(Arc::new(s));
    p
}

fn part(bytes: &[u8], name: &str) -> String {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut s = String::new();
    z.by_name(name).expect("part").read_to_string(&mut s).expect("UTF-8");
    s
}

fn inverted_map() -> Vec<(String, String)> {
    [
        ("bg1", "dk1"),
        ("tx1", "lt1"),
        ("bg2", "dk2"),
        ("tx2", "lt2"),
        ("accent1", "accent1"),
        ("accent2", "accent2"),
        ("accent3", "accent3"),
        ("accent4", "accent4"),
        ("accent5", "accent5"),
        ("accent6", "accent6"),
        ("hlink", "hlink"),
        ("folHlink", "folHlink"),
    ]
    .iter()
    .map(|(a, b)| (a.to_string(), b.to_string()))
    .collect()
}

fn cream() -> Background {
    Background::Fill { fill: Fill::solid(ColorRef::rgb(deckcraft_model::Rgba::rgb(0xFF, 0xF2, 0xCC))), bw_mode: None, shade_to_title: None }
}

#[test]
fn notes_color_map_is_written_and_read_back() {
    let p = deck(|s| s.notes_color_map = Some(inverted_map()));
    let bytes = deckcraft_pptx::export(&p).expect("export");
    let xml = part(&bytes, "ppt/notesSlides/notesSlide1.xml");
    assert!(xml.contains("<a:overrideClrMapping"), "{xml}");
    assert!(xml.contains(r#"bg1="dk1""#) && xml.contains(r#"tx1="lt1""#), "{xml}");
    assert!(!xml.contains("masterClrMapping"), "{xml}");
    let back = deckcraft_pptx::import(&bytes).expect("import");
    let map = back.slides[0].notes_color_map.clone().expect("notes colour map read back");
    let get = |k: &str| map.iter().find(|(a, _)| a == k).map(|(_, b)| b.clone());
    assert_eq!(get("bg1").as_deref(), Some("dk1"));
    assert_eq!(get("tx1").as_deref(), Some("lt1"));
    assert_eq!(get("accent3").as_deref(), Some("accent3"));
    // The slide's own map is untouched.
    assert_eq!(back.slides[0].color_map, None);
}

#[test]
fn notes_background_is_written_and_read_back() {
    let p = deck(|s| s.notes_background = Some(cream()));
    let bytes = deckcraft_pptx::export(&p).expect("export");
    let xml = part(&bytes, "ppt/notesSlides/notesSlide1.xml");
    let bg = xml.find("<p:bg>").expect("notes p:bg written");
    assert!(bg < xml.find("<p:spTree").expect("spTree"), "p:bg comes before p:spTree: {xml}");
    assert!(xml[bg..].contains(r#"val="FFF2CC""#), "{xml}");
    let back = deckcraft_pptx::import(&bytes).expect("import");
    assert_eq!(back.slides[0].notes_background, Some(cream()));
    assert_eq!(back.slides[0].background, None, "the slide's own background is untouched");
}

#[test]
fn notes_name_is_written_and_read_back() {
    let p = deck(|s| s.notes_name = Some("Speaker page".into()));
    let bytes = deckcraft_pptx::export(&p).expect("export");
    let xml = part(&bytes, "ppt/notesSlides/notesSlide1.xml");
    assert!(xml.contains(r#"<p:cSld name="Speaker page">"#), "{xml}");
    let back = deckcraft_pptx::import(&bytes).expect("import");
    assert_eq!(back.slides[0].notes_name.as_deref(), Some("Speaker page"));
}

#[test]
fn absent_notes_props_stay_absent() {
    let p = deck(|_| {});
    let bytes = deckcraft_pptx::export(&p).expect("export");
    let xml = part(&bytes, "ppt/notesSlides/notesSlide1.xml");
    assert!(xml.contains("<a:masterClrMapping/>"), "{xml}");
    assert!(!xml.contains("<p:bg>"), "{xml}");
    assert!(xml.contains("<p:cSld>"), "{xml}");
    let back = deckcraft_pptx::import(&bytes).expect("import");
    let s = &back.slides[0];
    assert_eq!((s.notes_color_map.clone(), s.notes_background.clone(), s.notes_name.clone()), (None, None, None));
}

#[test]
fn notes_props_alone_do_not_create_a_notes_page() {
    let p = deck(|s| {
        s.notes = TextBody::default();
        s.notes_color_map = Some(inverted_map());
        s.notes_background = Some(cream());
        s.notes_name = Some("x".into());
    });
    let bytes = deckcraft_pptx::export(&p).expect("export");
    let z = zip::ZipArchive::new(Cursor::new(&bytes)).expect("zip");
    assert!(z.file_names().all(|n| !n.starts_with("ppt/notesSlides/")));
}

#[test]
fn old_native_slides_default_to_no_notes_props() {
    let s: deckcraft_model::Slide = serde_json::from_str("{}").expect("decode");
    assert_eq!((s.notes_color_map, s.notes_background, s.notes_name), (None, None, None));
}
