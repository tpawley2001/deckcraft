//! Slides export as TIFF and BMP pictures, the other picture formats PowerPoint's Save As offers
//! besides PNG, JPEG and GIF: one file per slide, numbered like the PNG export.

use deckcraft_engine::Session;
use deckcraft_engine::cmd::file::{format_for_path, writable_format_for_path};
use serde_json::json;

fn blue_deck(slides: usize) -> Session {
    let mut s = Session::with_new();
    for _ in 1..slides {
        s.execute("slide.new", &json!({})).unwrap();
    }
    s.execute("design.background", &json!({"color": "#0000C8"})).unwrap();
    s
}

fn dir(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("deckcraft-tiffbmp-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn centre_rgb(bytes: &[u8]) -> (u32, u32, [u8; 3]) {
    let img = image::load_from_memory(bytes).expect("decodes").to_rgb8();
    let (w, h) = img.dimensions();
    let p = img.get_pixel(w / 2, h / 2).0;
    (w, h, p)
}

fn is_tiff(b: &[u8]) -> bool {
    b.starts_with(b"II*\0") || b.starts_with(b"MM\0*")
}

#[test]
fn tiff_and_bmp_extensions_name_their_formats() {
    assert_eq!(format_for_path("A.TIFF"), "tiff");
    assert_eq!(format_for_path("a.tif"), "tiff");
    assert_eq!(format_for_path("a.bmp"), "bmp");
    assert_eq!(writable_format_for_path("x.bmp"), Some("bmp"));
    assert_eq!(writable_format_for_path("x.tif"), Some("tiff"));
    assert_eq!(writable_format_for_path("x.tiff"), Some("tiff"));
}

#[test]
fn a_slide_exports_as_tiff() {
    let mut s = blue_deck(1);
    let d = dir("tiff");
    for name in ["slide.tiff", "slide.tif"] {
        let path = d.join(name);
        s.execute("file.export", &json!({"path": path.to_str().unwrap(), "scale": 1})).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        assert!(is_tiff(&bytes), "{name}: TIFF magic, got {:?}", &bytes[..bytes.len().min(4)]);
        assert_eq!(centre_rgb(&bytes), (960, 540, [0, 0, 200]), "{name}");
    }
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_slide_exports_as_bmp() {
    let mut s = blue_deck(1);
    let d = dir("bmp");
    let path = d.join("slide.bmp");
    s.execute("file.export", &json!({"path": path.to_str().unwrap(), "scale": 0.5})).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    assert!(bytes.starts_with(b"BM"));
    assert_eq!(centre_rgb(&bytes), (480, 270, [0, 0, 200]));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn all_slides_export_as_numbered_bmp_files() {
    let mut s = blue_deck(3);
    let d = dir("all");
    let path = d.join("deck.bmp");
    let r = s.execute("file.export", &json!({"path": path.to_str().unwrap(), "all": true, "scale": 0.1})).unwrap();
    let files: Vec<String> = r["files"].as_array().unwrap().iter().map(|f| f.as_str().unwrap().to_string()).collect();
    let want: Vec<String> = (1..=3).map(|k| d.join(format!("deck{k}.bmp")).to_string_lossy().into_owned()).collect();
    assert_eq!(files, want);
    for f in &files {
        assert!(std::fs::read(f).unwrap().starts_with(b"BM"), "{f}");
    }
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_transparent_background_is_refused_for_bmp() {
    let mut s = blue_deck(1);
    let d = dir("transp");
    let path = d.join("x.bmp");
    assert!(s.execute("file.export", &json!({"path": path.to_str().unwrap(), "transparentBackground": true})).is_err());
    assert!(!path.exists());
    let _ = std::fs::remove_dir_all(&d);
}
