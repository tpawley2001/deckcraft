//! RC4 CryptoAPI encryption of PowerPoint 97-2003 documents ([MS-PPT] 2.3.7, [MS-OFFCRYPTO] 2.3.5).
//! Stubs: to be implemented.

/// The RC4 key for `block` ([MS-OFFCRYPTO] 2.3.5.2).
pub fn rc4_cryptoapi_key(_password: &str, _salt: &[u8; 16], _key_bits: u32, _block: u32) -> Vec<u8> {
    todo!("P03-030")
}

/// XOR `data` in place with the RC4 keystream of `key`.
pub fn rc4(_key: &[u8], _data: &mut [u8]) {
    todo!("P03-030")
}

/// Encrypt a document's streams with `password` (inverse of the import-side decryption).
pub(crate) fn encrypt_streams(
    _current_user: &[u8],
    _document: &[u8],
    _pictures: &[u8],
    _password: &str,
    _salt: [u8; 16],
    _key_bits: u32,
) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    todo!("P03-030")
}
