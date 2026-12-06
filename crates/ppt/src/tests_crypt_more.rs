//! More encrypted `.ppt` cases ([MS-PPT] 2.3.7): the picture stream, 40-bit keys, the
//! `CryptSession10Container` limits and damaged encrypted documents.

use super::streams;
use crate::crypt::encrypt_streams;

const SALT: [u8; 16] = [9, 8, 7, 6, 5, 4, 3, 2, 1, 0, 0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0xFF];
const PLAIN: u32 = 0xE391_C05F;

fn utf16(s: &str) -> Vec<u8> {
    s.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

fn build(cu: &[u8], doc: &[u8], pics: &[u8]) -> Vec<u8> {
    crate::cfb::build(&[("Current User", cu), ("PowerPoint Document", doc), ("Pictures", pics)])
}

fn encrypted(password: &str, bits: u32) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    let (cu, doc, pics) = streams(PLAIN);
    encrypt_streams(&cu, &doc, &pics, password, SALT, bits)
}

/// The offset of the `CryptSession10Container` body in an encrypted document stream.
fn crypt_body(doc: &[u8]) -> usize {
    let at = doc.windows(2).rposition(|w| w == [0x14, 0x2F]).unwrap();
    at + 6
}

#[test]
fn the_streams_are_really_encrypted_and_pictures_come_back() {
    let (cu, doc, pics) = streams(PLAIN);
    let plain = crate::import(&build(&cu, &doc, &pics)).unwrap();
    assert!(contains(&doc, &utf16("Say hello")));
    for bits in [40, 56, 128] {
        let (ecu, edoc, epics) = encrypted("s3cret", bits);
        assert!(!contains(&edoc, &utf16("Say hello")), "{bits}-bit: the text is hidden");
        assert!(!contains(&epics, b"IHDR"), "{bits}-bit: the picture is hidden");
        let p = crate::import_with_password(&build(&ecu, &edoc, &epics), "s3cret").unwrap();
        assert_eq!(p.slides[0].notes.text(), plain.slides[0].notes.text());
        assert!(!plain.media.is_empty());
        let data = |p: &deckcraft_model::Presentation| p.media.iter().map(|m| m.data.to_vec()).collect::<Vec<_>>();
        assert_eq!(data(&p), data(&plain), "{bits}-bit: the picture decrypts");
    }
}

#[test]
fn a_forty_bit_key_with_another_password_is_refused() {
    let (cu, doc, pics) = encrypted("pässwörd", 40);
    let f = build(&cu, &doc, &pics);
    assert!(crate::import_with_password(&f, "pässwörd").is_ok());
    assert!(matches!(crate::import_with_password(&f, "passwort"), Err(crate::PptError::WrongPassword)));
    assert!(matches!(crate::import_with_password(&f, ""), Err(crate::PptError::WrongPassword)));
}

#[test]
fn unsupported_encryptions_say_encrypted() {
    let (cu, doc, pics) = encrypted("hello", 128);
    let body = crypt_body(&doc);
    // Version 4.4 (agile), salt size 8, verifier hash size 32, AES as the algorithm, a 192-bit
    // key, a header size past the cap.
    let header_end = body + 12 + 34;
    let edits: [(usize, &[u8]); 6] = [
        (body + 2, &[4, 0]),
        (header_end, &8u32.to_le_bytes()),
        (header_end + 36, &32u32.to_le_bytes()),
        (body + 12 + 8, &0x660Eu32.to_le_bytes()),
        (body + 12 + 16, &192u32.to_le_bytes()),
        (body + 8, &0x10_0000u32.to_le_bytes()),
    ];
    for (at, bytes) in edits {
        let mut d = doc.clone();
        d[at..at + bytes.len()].copy_from_slice(bytes);
        assert!(matches!(crate::import_with_password(&build(&cu, &d, &pics), "hello"), Err(crate::PptError::Encrypted)), "edit at {at}");
    }
    // The encrypted token with no encryptSessionPersistIdRef (e.g. an older obfuscation).
    let (pcu, pdoc, ppics) = streams(0xF3D1_C4DF);
    assert!(matches!(crate::import_with_password(&build(&pcu, &pdoc, &ppics), "hello"), Err(crate::PptError::Encrypted)));
}

#[test]
fn hostile_encrypted_documents_never_panic() {
    let (cu, doc, pics) = encrypted("hello", 128);
    for at in (0..doc.len().saturating_sub(4)).step_by(5) {
        for v in [0u32, 1, 0x7FFF_FFFF, 0xFFFF_FFFF, 0x0000_FFFF, 0xF00F_000F] {
            let mut d = doc.clone();
            d[at..at + 4].copy_from_slice(&v.to_le_bytes());
            let _ = crate::import_with_password(&build(&cu, &d, &pics), "hello");
        }
    }
    for cut in (0..doc.len()).step_by(7) {
        let _ = crate::import_with_password(&build(&cu, &doc[..cut], &pics[..cut.min(pics.len())]), "hello");
    }
    for at in (0..pics.len().saturating_sub(4)).step_by(3) {
        let mut p = pics.clone();
        p[at..at + 4].copy_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
        let _ = crate::import_with_password(&build(&cu, &doc, &p), "hello");
    }
}

/// `file.open {path, password}` opens an encrypted `.ppt`; a wrong or missing password says why,
/// and the journal never keeps the password.
#[test]
fn file_open_takes_the_password() {
    let (cu, doc, pics) = encrypted("open sesame", 128);
    let dir = std::env::temp_dir().join(format!("deckcraft-ppt-crypt-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("Locked.ppt");
    std::fs::write(&path, build(&cu, &doc, &pics)).unwrap();
    let path = path.to_string_lossy().to_string();
    let mut s = deckcraft_engine::Session::new();
    let err = s.execute("file.open", &serde_json::json!({"path": path, "password": "sesame"})).unwrap_err().to_string();
    assert!(err.ends_with("Locked.ppt: incorrect password"), "{err}");
    let err = s.execute("file.open", &serde_json::json!({"path": path})).unwrap_err().to_string();
    assert!(err.contains("password-protected"), "{err}");
    let r = s.execute("file.open", &serde_json::json!({"path": path, "password": "open sesame"})).unwrap();
    assert_eq!(r["slides"], 1);
    assert_eq!(s.doc().unwrap().doc.slides[0].notes.text(), "Say hello\nThen wave");
    assert!(!format!("{:?}", s.journal).contains("open sesame"), "the journal keeps no password");
    std::fs::remove_dir_all(&dir).ok();
}
