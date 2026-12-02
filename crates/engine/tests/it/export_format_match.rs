//! `file.export` with an explicit `format` writes only when the file name's extension names the
//! same writer (storytold/deckcraft#2567); a mismatch is refused and leaves any existing file as it
//! was. Extensionless names and extensions DeckCraft doesn't write keep the explicit format.

use deckcraft_engine::Session;
use serde_json::json;

fn dir(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("deckcraft-exportmatch-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

const OLD: &[u8] = b"existing file, must survive";

#[test]
fn mismatched_explicit_format_is_refused_and_writes_nothing() {
    let d = dir("mismatch");
    let mut s = Session::with_new();
    for (name, format) in [
        ("deck.pptm", "deckcraft"),
        ("deck.pptm", "pptx"),
        ("DECK.PPTM", "deckcraft"),
        ("deck.odp", "pptx"),
        ("deck.pptx", "deckcraft"),
        ("deck.pdf", "png"),
        ("slide.png", "jpeg"),
        ("deck.deckcraft", "pptx"),
        ("deck.ppsx", "picture-presentation"),
    ] {
        let path = d.join(name);
        std::fs::write(&path, OLD).unwrap();
        let e = s
            .execute("file.export", &json!({"path": path.to_str().unwrap(), "format": format, "scale": 0.1}))
            .expect_err(&format!("{name} + {format} must be refused"))
            .to_string();
        assert!(e.contains(name), "{name} + {format}: error names the file: {e}");
        assert!(e.contains(format), "{name} + {format}: error names the format: {e}");
        assert!(e.contains("match"), "{name} + {format}: {e}");
        assert_eq!(std::fs::read(&path).unwrap(), OLD, "{name} + {format}: existing file untouched");
    }
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn matching_and_alias_formats_still_export() {
    let d = dir("match");
    let mut s = Session::with_new();
    for (name, format, magic) in [
        ("a.pptx", "pptx", &b"PK"[..]),
        ("b.PPTX", "pptx", b"PK"),
        ("c.pptm", "pptm", b"PK"),
        ("d.pdf", "pdf", b"%PDF"),
        ("e.png", "png", b"\x89PNG"),
        ("f.jpg", "jpeg", b"\xff\xd8"),
        ("g.jpeg", "jpg", b"\xff\xd8"),
        ("h.tif", "tiff", b"II"),
        ("i.tiff", "tif", b"II"),
        ("j.gif", "gif", b"GIF8"),
        ("k.pptx", "picture-presentation", b"PK"),
    ] {
        let path = d.join(name);
        s.execute("file.export", &json!({"path": path.to_str().unwrap(), "format": format, "scale": 0.1}))
            .unwrap_or_else(|e| panic!("{name} + {format}: {e}"));
        let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(bytes.starts_with(magic), "{name} + {format}: starts with {magic:?}");
    }
    for (name, format) in [("l.txt", "outline"), ("m.txt", "txt"), ("n.md", "outline"), ("o.md", "txt")] {
        let path = d.join(name);
        s.execute("file.export", &json!({"path": path.to_str().unwrap(), "format": format})).unwrap_or_else(|e| panic!("{name} + {format}: {e}"));
        assert!(path.exists(), "{name} written");
    }
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn extensionless_or_unwritable_extension_keeps_explicit_format() {
    let d = dir("noext");
    let mut s = Session::with_new();
    for (name, format, magic) in
        [("out", "png", &b"\x89PNG"[..]), ("out2", "pptx", b"PK"), ("slide.svg", "png", b"\x89PNG"), ("deck.zip", "pptx", b"PK")]
    {
        let path = d.join(name);
        s.execute("file.export", &json!({"path": path.to_str().unwrap(), "format": format, "scale": 0.1}))
            .unwrap_or_else(|e| panic!("{name} + {format}: {e}"));
        assert!(std::fs::read(&path).unwrap().starts_with(magic), "{name} + {format}");
    }
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn no_format_still_follows_the_path() {
    let d = dir("nofmt");
    let mut s = Session::with_new();
    let path = d.join("deck.pptm");
    s.execute("file.export", &json!({"path": path.to_str().unwrap()})).unwrap();
    assert!(std::fs::read(&path).unwrap().starts_with(b"PK"));
    let _ = std::fs::remove_dir_all(&d);
}
