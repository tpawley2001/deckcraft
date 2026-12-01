//! Opening an OpenDocument presentation (`.odp`) goes through the usual open path, whatever the
//! file is called; a zip that is not one is refused as before.

use std::io::{Cursor, Write};

use deckcraft_engine::Session;
use deckcraft_engine::cmd::base64_encode;
use serde_json::json;

const NS: &str = r#"xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:draw="urn:oasis:names:tc:opendocument:xmlns:drawing:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" xmlns:svg="urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0""#;

fn zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let stored = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for (name, data) in entries {
        z.start_file(*name, stored).expect("start");
        z.write_all(data).expect("write");
    }
    z.finish().expect("finish").into_inner()
}

fn odp() -> Vec<u8> {
    let content = format!(
        r#"<office:document-content {NS}><office:body><office:presentation><draw:page draw:name="A"><draw:frame svg:x="1cm" svg:y="1cm" svg:width="10cm" svg:height="2cm"><draw:text-box><text:p>First</text:p></draw:text-box></draw:frame></draw:page><draw:page draw:name="B"/></office:presentation></office:body></office:document-content>"#
    );
    zip(&[("mimetype", b"application/vnd.oasis.opendocument.presentation"), ("content.xml", content.as_bytes())])
}

fn open(bytes: &[u8], name: &str) -> (Session, Result<serde_json::Value, deckcraft_engine::EngineError>) {
    let mut s = Session::new();
    let r = s.execute("file.openBytes", &json!({"name": name, "data": base64_encode(bytes)}));
    (s, r)
}

#[test]
fn opens_odp_even_under_another_name() {
    for name in ["talk.odp", "talk.bin"] {
        let (s, r) = open(&odp(), name);
        r.expect("opens");
        let p = &s.doc().expect("doc").doc;
        assert_eq!(p.slides.len(), 2, "{name}");
        assert!(p.slides[0].shapes.iter().any(|sh| sh.text.as_ref().is_some_and(|t| t.text() == "First")));
    }
}

#[test]
fn a_zip_without_the_odp_mimetype_is_still_refused() {
    let (_, r) = open(&zip(&[("mimetype", b"application/zip"), ("content.xml", b"<a/>")]), "other.odp");
    assert!(r.is_err());
}
