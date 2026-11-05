//! Edit and old-file guards for a layout's `matchingName` and `showMasterPhAnim`.
use deckcraft_model::{Layout, defaults};
use std::io::{Cursor, Read};
use std::sync::Arc;

fn layout_part(bytes: &[u8], name: &str) -> String {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut s = String::new();
    z.by_name(name).expect("part").read_to_string(&mut s).expect("UTF-8");
    s
}

#[test]
fn old_native_layout_decodes_without_new_fields() {
    let l: Layout = serde_json::from_str(r#"{"name":"Old","showMasterShapes":true}"#).expect("decode");
    assert_eq!(l.matching_name, None);
    assert_eq!(l.show_master_placeholder_animations, None);
    let json = serde_json::to_string(&l).expect("encode");
    assert!(!json.contains("matchingName") && !json.contains("showMasterPlaceholderAnimations"));
}

#[test]
fn renaming_a_layout_keeps_its_matching_name() {
    let mut p = defaults::new_presentation(None);
    {
        let m = Arc::make_mut(&mut p.masters[0]);
        let l = &mut m.layouts[0];
        l.matching_name = Some("Title <Slide>".into());
        l.show_master_placeholder_animations = Some(false);
        l.name = "Renamed".into();
    }
    let bytes = deckcraft_pptx::export(&p).expect("export");
    let q = deckcraft_pptx::import(&bytes).expect("import");
    let l = &q.masters[0].layouts[0];
    assert_eq!(l.name, "Renamed");
    assert_eq!(l.matching_name.as_deref(), Some("Title <Slide>"));
    assert_eq!(l.show_master_placeholder_animations, Some(false));
    let xml = layout_part(&bytes, "ppt/slideLayouts/slideLayout1.xml");
    assert!(xml.contains("matchingName=\"Title &lt;Slide&gt;\""), "{xml}");
}
