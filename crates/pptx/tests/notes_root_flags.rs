//! The notes page's `showMasterSp` / `showMasterPhAnim` (ECMA-376 Part 1 §19.3.1.28) are kept
//! apart from the slide's own flags of the same names.

use deckcraft_model::{LayoutType, Presentation, defaults, text::TextBody};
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

fn root_tag(bytes: &[u8], name: &str, tag: &str) -> String {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut s = String::new();
    z.by_name(name).expect("part").read_to_string(&mut s).expect("UTF-8");
    let start = s.find(&format!("<{tag} ")).expect("root");
    let end = start + s[start..].find('>').expect("root end");
    s[start..end].to_string()
}

#[test]
fn slide_and_notes_root_flags_differ_and_survive() {
    let p = deck(|s| {
        s.show_master_shapes = false;
        s.show_master_placeholder_animations = Some(true);
        s.notes_show_master_shapes = Some(true);
        s.notes_show_master_placeholder_animations = Some(false);
    });
    let bytes = deckcraft_pptx::export(&p).expect("export");
    let sld = root_tag(&bytes, "ppt/slides/slide1.xml", "p:sld");
    assert!(sld.contains(r#"showMasterSp="0""#) && sld.contains(r#"showMasterPhAnim="1""#), "{sld}");
    let notes = root_tag(&bytes, "ppt/notesSlides/notesSlide1.xml", "p:notes");
    assert!(notes.contains(r#"showMasterSp="1""#) && notes.contains(r#"showMasterPhAnim="0""#), "{notes}");

    let back = deckcraft_pptx::import(&bytes).expect("import");
    let s = &back.slides[0];
    assert!(!s.show_master_shapes);
    assert_eq!(s.show_master_placeholder_animations, Some(true));
    assert_eq!(s.notes_show_master_shapes, Some(true));
    assert_eq!(s.notes_show_master_placeholder_animations, Some(false));
}

#[test]
fn notes_flags_alone_do_not_create_a_notes_page() {
    let p = deck(|s| {
        s.notes = TextBody::default();
        s.notes_show_master_shapes = Some(false);
    });
    let bytes = deckcraft_pptx::export(&p).expect("export");
    let z = zip::ZipArchive::new(Cursor::new(&bytes)).expect("zip");
    assert!(z.file_names().all(|n| !n.starts_with("ppt/notesSlides/")));
}

#[test]
fn old_native_slides_default_to_no_notes_flags() {
    let s: deckcraft_model::Slide = serde_json::from_str("{}").expect("decode");
    assert_eq!(s.notes_show_master_shapes, None);
    assert_eq!(s.notes_show_master_placeholder_animations, None);
}
