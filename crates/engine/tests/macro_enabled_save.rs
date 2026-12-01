//! Saving a deck opened from a macro-enabled file (`.pptm`, `.potm`, `.ppsm`) writes it back in
//! place as a macro-enabled package with its VBA project unchanged, as PowerPoint's Save does.
//! Saving it under a `.pptx` name drops the project. Formats we can't write still ask for a name.

use std::io::{Cursor, Read};
use std::path::PathBuf;

use deckcraft_engine::Session;
use deckcraft_engine::cmd::file::{format_for_path, writable_format_for_path};
use deckcraft_model::defaults;
use serde_json::json;

const VBA: &[u8] = b"\xd0\xcf\x11\xe0 opaque test project";
const RT_VBA: &str = "http://schemas.microsoft.com/office/2006/relationships/vbaProject";

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("deckcraft-macro-save-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

fn macro_deck(ext: &str) -> Vec<u8> {
    let mut p = defaults::new_presentation(None);
    p.vba_project = Some(VBA.to_vec());
    deckcraft_pptx::export_as(&p, ext).expect("export macro-enabled deck")
}

fn part(bytes: &[u8], name: &str) -> Option<Vec<u8>> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut e = zip.by_name(name).ok()?;
    let mut d = vec![];
    e.read_to_end(&mut d).expect("read part");
    Some(d)
}

fn text(bytes: &[u8], name: &str) -> String {
    String::from_utf8(part(bytes, name).unwrap_or_default()).unwrap_or_default()
}

#[test]
fn macro_enabled_extensions_map_to_their_formats() {
    assert_eq!(format_for_path("A.PPTM"), "pptm");
    assert_eq!(format_for_path("deck.potm"), "potm");
    assert_eq!(format_for_path("show.ppsm"), "ppsm");
    assert_eq!(writable_format_for_path("deck.potm"), Some("potm"));
    assert_eq!(writable_format_for_path("deck.pptm"), Some("pptm"));
    assert_eq!(writable_format_for_path("deck.odp"), Some("odp"));
    assert_eq!(writable_format_for_path("deck.ppt"), None);
}

#[test]
fn ctrl_s_saves_macro_enabled_decks_in_place_with_their_project() {
    let dir = scratch("inplace");
    for (ext, kind) in [("pptm", "presentation"), ("potm", "template"), ("ppsm", "slideshow")] {
        let path = dir.join(format!("deck.{ext}"));
        let original = macro_deck(ext);
        std::fs::write(&path, &original).expect("write deck");
        let mut s = Session::new();
        s.execute("file.open", &json!({"path": path.to_str().unwrap()})).expect("open");
        // Make the save observable: the file must be rewritten, not left alone.
        s.execute("file.properties", &json!({"title": "Saved again"})).expect("edit");
        let v = s.execute("file.save", &json!({})).expect("save");
        assert_ne!(v["needsPath"], true, "{ext}: saved in place, no Save As prompt: {v}");
        let saved = std::fs::read(&path).expect("read back");
        assert_ne!(saved, original, "{ext}: the file was rewritten");
        let ct = text(&saved, "[Content_Types].xml");
        assert!(ct.contains(&format!("application/vnd.ms-powerpoint.{kind}.macroEnabled.main+xml")), "{ext}: {ct}");
        assert_eq!(part(&saved, "ppt/vbaProject.bin").as_deref(), Some(VBA), "{ext}: VBA project kept byte for byte");
        assert!(text(&saved, "ppt/_rels/presentation.xml.rels").contains(RT_VBA), "{ext}: project relationship");
        assert!(text(&saved, "docProps/core.xml").contains("Saved again"), "{ext}: the edit was saved");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn saving_a_macro_deck_as_pptx_drops_the_project() {
    let dir = scratch("aspptx");
    let src = dir.join("deck.pptm");
    std::fs::write(&src, macro_deck("pptm")).expect("write deck");
    let mut s = Session::new();
    s.execute("file.open", &json!({"path": src.to_str().unwrap()})).expect("open");
    let copy = dir.join("copy.pptx");
    s.execute("file.save", &json!({"path": copy.to_str().unwrap()})).expect("save as pptx");
    let saved = std::fs::read(&copy).expect("read copy");
    let ct = text(&saved, "[Content_Types].xml");
    assert!(ct.contains("application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml"), "{ct}");
    assert!(!ct.contains("macroEnabled"), "{ct}");
    assert!(part(&saved, "ppt/vbaProject.bin").is_none());
    assert!(!text(&saved, "ppt/_rels/presentation.xml.rels").contains(RT_VBA));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn formats_we_cannot_write_still_ask_for_a_new_name() {
    let dir = scratch("refuse");
    let src = dir.join("deck.pptx");
    std::fs::write(&src, deckcraft_pptx::export(&defaults::new_presentation(None)).expect("export")).expect("write");
    let mut s = Session::new();
    s.execute("file.open", &json!({"path": src.to_str().unwrap()})).expect("open");
    for ext in ["ppt", "pps"] {
        let path = dir.join(format!("deck.{ext}"));
        std::fs::write(&path, b"ORIGINAL").expect("write");
        s.doc_mut().expect("doc").path = Some(path.to_str().unwrap().to_string());
        let v = s.execute("file.save", &json!({})).expect("save");
        assert_eq!(v["needsPath"], true, "{ext}: {v}");
        assert_eq!(std::fs::read(&path).expect("read"), b"ORIGINAL", "{ext}: untouched");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
