//! Password-protected PowerPoint 97-2003 files: RC4 CryptoAPI ([MS-PPT] 2.3.7, [MS-OFFCRYPTO]
//! 2.3.5). Known answers computed independently (Python hashlib); salt = bytes 0x00..=0x0F.

use super::{file_with, streams};
use crate::crypt::{encrypt_streams, rc4, rc4_cryptoapi_key};

const SALT: [u8; 16] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
const PLAIN: u32 = 0xE391_C05F;

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

#[test]
fn rc4_cryptoapi_keys_match_known_answers() {
    let cases: [(&str, u32, u32, &str); 5] = [
        ("hello", 128, 0, "4b9aee9786bccd6e5a1efa50bb20ff14"),
        ("hello", 128, 7, "ecd3f2f959d646f4c25fe6f988bc19c1"),
        ("hello", 40, 0, "4b9aee97860000000000000000000000"),
        ("pässwörd", 56, 3, "cd1b391cda7134"),
        ("", 128, 0, "0e17a116fe445d781354888bc6bb0817"),
    ];
    for (pw, bits, block, want) in cases {
        assert_eq!(hex(&rc4_cryptoapi_key(pw, &SALT, bits, block)), want, "password {pw:?}, {bits} bits, block {block}");
    }
}

#[test]
fn rc4_matches_the_known_vector() {
    let mut d = b"Plaintext".to_vec();
    rc4(b"Key", &mut d);
    assert_eq!(hex(&d), "bbf316e8d940af0ad3");
}

fn encrypted_file(password: &str, key_bits: u32) -> Vec<u8> {
    let (cu, doc, pics) = streams(PLAIN);
    let (cu, doc, pics) = encrypt_streams(&cu, &doc, &pics, password, SALT, key_bits);
    crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)])
}

#[test]
fn an_encrypted_deck_opens_with_its_password() {
    let plain = crate::import(&file_with(PLAIN)).expect("plain deck");
    for bits in [128, 40] {
        let f = encrypted_file("hello", bits);
        let p = crate::import_with_password(&f, "hello").unwrap_or_else(|e| panic!("{bits}-bit deck: {e}"));
        assert_eq!(p.slides.len(), plain.slides.len(), "{bits}-bit deck");
        let text = |p: &deckcraft_model::Presentation| p.slides[0].shapes.iter().filter_map(|s| s.text.as_ref().map(|t| t.text())).collect::<Vec<_>>();
        assert_eq!(text(&p), text(&plain), "{bits}-bit deck keeps its slide text");
    }
}

#[test]
fn a_wrong_password_is_refused_and_plain_import_still_says_encrypted() {
    let f = encrypted_file("hello", 128);
    assert!(matches!(crate::import_with_password(&f, "Hello"), Err(crate::PptError::WrongPassword)));
    assert!(matches!(crate::import(&f), Err(crate::PptError::Encrypted)));
}

#[test]
fn an_unencrypted_deck_opens_whatever_password_is_given() {
    assert!(crate::import_with_password(&file_with(PLAIN), "anything").is_ok());
}
