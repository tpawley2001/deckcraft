//! Saving a password-protected package: agile encryption (MS-OFFCRYPTO §2.3.4.10 - §2.3.4.15)
//! that our own decryptor (cross-checked against an independent implementation, see crypt.rs tests)
//! reads back.

use deckcraft_pptx::{PptxError, crypt};

const PASSWORD: &str = "Save-Me-Passw0rd!";

fn plain() -> Vec<u8> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/plain.pptx");
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn fixed() -> crypt::EncryptRandom {
    crypt::EncryptRandom {
        key_data_salt: [0x11; 16],
        password_salt: [0x22; 16],
        secret_key: [0x33; 32],
        verifier_input: [0x44; 16],
        hmac_key: [0x55; 64],
    }
}

/// The root stream `name` of a compound file, found by scanning: enough to check the header bytes.
fn encryption_info_head(file: &[u8]) -> Vec<u8> {
    let sig = [0x04u8, 0x00, 0x04, 0x00, 0x40, 0x00, 0x00, 0x00];
    let at = file.windows(sig.len()).position(|w| w == sig).expect("an agile 4.4 EncryptionInfo header (04 00 04 00 40 00 00 00)");
    file[at..(at + 4096).min(file.len())].to_vec()
}

#[test]
fn a_saved_package_is_encrypted_and_asks_for_its_password() {
    let out = crypt::encrypt(&plain(), PASSWORD).expect("encrypt");
    assert!(deckcraft_pptx::is_encrypted(&out));
    assert!(!deckcraft_pptx::sniff(&out));
    assert!(matches!(deckcraft_pptx::import(&out), Err(PptxError::PasswordRequired)));
}

#[test]
fn the_right_password_gives_back_the_package_byte_for_byte() {
    let plain = plain();
    let out = crypt::encrypt(&plain, PASSWORD).expect("encrypt");
    assert_eq!(crypt::decrypt(&out, Some(PASSWORD)).expect("decrypt"), plain);
    let p = deckcraft_pptx::import_with_password(&out, Some(PASSWORD)).expect("import");
    assert!(!p.slides.is_empty());
}

#[test]
fn the_wrong_password_is_a_wrong_password() {
    let out = crypt::encrypt(&plain(), PASSWORD).expect("encrypt");
    assert!(matches!(deckcraft_pptx::import_with_password(&out, Some("nope")), Err(PptxError::WrongPassword)));
}

#[test]
fn office_default_parameters_are_written() {
    let out = crypt::encrypt_with(&plain(), PASSWORD, &fixed()).expect("encrypt");
    let head = String::from_utf8_lossy(&encryption_info_head(&out)[8..]).into_owned();
    for want in [
        "keyBits=\"256\"",
        "hashAlgorithm=\"SHA512\"",
        "spinCount=\"100000\"",
        "cipherChaining=\"ChainingModeCBC\"",
        "http://schemas.microsoft.com/office/2006/keyEncryptor/password",
    ] {
        assert!(head.contains(want), "EncryptionInfo XML lacks {want}");
    }
}

#[test]
fn fixed_randoms_are_deterministic_and_real_randoms_differ() {
    let plain = plain();
    let a = crypt::encrypt_with(&plain, PASSWORD, &fixed()).expect("a");
    let b = crypt::encrypt_with(&plain, PASSWORD, &fixed()).expect("b");
    assert_eq!(a, b);
    let c = crypt::encrypt(&plain, PASSWORD).expect("c");
    let d = crypt::encrypt(&plain, PASSWORD).expect("d");
    assert_ne!(c, d, "two saves must use fresh salts and keys");
}

#[test]
fn odd_sized_multi_segment_packages_round_trip() {
    // Not a zip: encrypt/decrypt work on any bytes. 3 segments of 4096 plus a tail not a multiple of 16.
    let data: Vec<u8> = (0..(4096 * 3 + 37)).map(|i| (i * 7 % 251) as u8).collect();
    for small in [&data[..5], &data[..4096], &data[..]] {
        let out = crypt::encrypt_with(small, PASSWORD, &fixed()).expect("encrypt");
        assert_eq!(crypt::decrypt(&out, Some(PASSWORD)).expect("decrypt"), small);
    }
}

#[test]
fn a_tampered_payload_fails_the_integrity_check() {
    let plain = plain();
    let mut out = crypt::encrypt_with(&plain, PASSWORD, &fixed()).expect("encrypt");
    // Flip a byte near the end of the file: inside the EncryptedPackage stream's last sector.
    let n = out.len();
    let i = n - 600;
    out[i] ^= 0x5a;
    let r = crypt::decrypt(&out, Some(PASSWORD));
    assert!(r.map(|p| p != plain).unwrap_or(true), "tampering went unnoticed");
}
