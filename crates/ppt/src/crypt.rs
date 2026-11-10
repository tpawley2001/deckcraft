//! RC4 CryptoAPI encryption of PowerPoint 97-2003 documents ([MS-PPT] 2.3.7, [MS-OFFCRYPTO] 2.3.5).
//!
//! An encrypted document keeps its `CurrentUserAtom`, `UserEditAtom`s, `PersistDirectoryAtom`s
//! and the `CryptSession10Container` in the clear. Every other persist object is encrypted, header
//! and body together, with an RC4 stream keyed for block = its persist object identifier. Each
//! record of the `Pictures` stream is encrypted the same way with the block 0 key.

use std::collections::HashSet;

use sha1::{Digest, Sha1};

use crate::PptError;
use crate::cfb::{u16_at, u32_at};
use crate::doc::{self, rt};
use crate::record::Rec;

/// `EncryptionHeader.Flags.fCryptoAPI`.
const F_CRYPTO_API: u32 = 0x04;
/// `AlgID` RC4.
const ALG_RC4: u32 = 0x6801;
/// `AlgIDHash` SHA-1.
const ALG_SHA1: u32 = 0x8004;
/// The fixed part of an `EncryptionHeader` before the CSP name.
const HEADER_FIXED: usize = 32;
/// The largest `EncryptionHeader` accepted (the CSP name is a short provider name).
const MAX_HEADER: usize = 1024;
/// Decryption work, in bytes, beyond which overlapping hostile objects are refused.
const WORK_FACTOR: usize = 4;

/// The RC4 key for `block` ([MS-OFFCRYPTO] 2.3.5.2): SHA-1 of the salt and the UTF-16LE password,
/// then SHA-1 of that and the block number; `key_bits / 8` bytes of it, and for a 40-bit key those
/// 5 bytes padded with zeros to 16.
pub fn rc4_cryptoapi_key(password: &str, salt: &[u8; 16], key_bits: u32, block: u32) -> Vec<u8> {
    let mut h = Sha1::new();
    h.update(salt);
    for unit in password.encode_utf16() {
        h.update(unit.to_le_bytes());
    }
    let h0 = h.finalize();
    let mut h = Sha1::new();
    h.update(h0);
    h.update(block.to_le_bytes());
    let hfinal = h.finalize();
    let bits = if key_bits == 0 { 40 } else { key_bits.clamp(40, 160) };
    let len = (bits / 8) as usize;
    let mut key: Vec<u8> = hfinal.iter().copied().take(len).collect();
    if bits == 40 {
        key.resize(16, 0);
    }
    key
}

/// An RC4 keystream.
struct Rc4 {
    s: [u8; 256],
    i: u8,
    j: u8,
}

impl Rc4 {
    fn new(key: &[u8]) -> Self {
        let mut s = [0u8; 256];
        for (k, v) in s.iter_mut().enumerate() {
            *v = k as u8;
        }
        let mut j = 0u8;
        for k in 0..256 {
            let kb = if key.is_empty() { 0 } else { key.get(k % key.len()).copied().unwrap_or(0) };
            j = j.wrapping_add(s[k]).wrapping_add(kb);
            s.swap(k, j as usize);
        }
        Rc4 { s, i: 0, j: 0 }
    }

    fn apply(&mut self, data: &mut [u8]) {
        for b in data {
            self.i = self.i.wrapping_add(1);
            self.j = self.j.wrapping_add(self.s[self.i as usize]);
            self.s.swap(self.i as usize, self.j as usize);
            let t = self.s[self.i as usize].wrapping_add(self.s[self.j as usize]);
            *b ^= self.s[t as usize];
        }
    }
}

/// XOR `data` in place with the RC4 keystream of `key`.
pub fn rc4(key: &[u8], data: &mut [u8]) {
    Rc4::new(key).apply(data);
}

/// Encrypt or decrypt (RC4 is its own inverse) the record whose header starts at `at` in `bytes`,
/// header and body in one keystream. `decrypting` says whether the header is read after (cipher
/// text in) or before (plain text in) applying the keystream. Returns the bytes processed.
fn crypt_record(bytes: &mut [u8], at: usize, key: &[u8], decrypting: bool) -> usize {
    let mut cipher = Rc4::new(key);
    let head_end = at.saturating_add(8).min(bytes.len());
    let plain_len = if decrypting { None } else { u32_at(bytes, at.saturating_add(4)) };
    let Some(head) = bytes.get_mut(at..head_end) else { return 0 };
    cipher.apply(head);
    let len = if decrypting { u32_at(bytes, at.saturating_add(4)) } else { plain_len };
    let end = head_end.saturating_add(len.unwrap_or(0) as usize).min(bytes.len());
    if let Some(body) = bytes.get_mut(head_end..end) {
        cipher.apply(body);
    }
    end - at.min(end)
}

/// The persist object whose header starts at `at` in the cipher text `src`, decrypted.
fn decrypt_object(src: &[u8], at: usize, key: &[u8]) -> Vec<u8> {
    let mut cipher = Rc4::new(key);
    let head_end = at.saturating_add(8).min(src.len());
    let mut plain = src.get(at..head_end).map(<[u8]>::to_vec).unwrap_or_default();
    cipher.apply(&mut plain);
    let end = head_end.saturating_add(u32_at(&plain, 4).unwrap_or(0) as usize).min(src.len());
    let start = plain.len();
    plain.extend_from_slice(src.get(head_end..end).unwrap_or(&[]));
    if let Some(body) = plain.get_mut(start..) {
        cipher.apply(body);
    }
    plain
}

/// The parameters of a `CryptSession10Container` ([MS-OFFCRYPTO] 2.3.5.1, 2.3.4.6-2.3.4.9).
struct Session {
    key_bits: u32,
    salt: [u8; 16],
    verifier: [u8; 16],
    verifier_hash: [u8; 20],
}

/// Read an RC4 CryptoAPI `EncryptionInfo`; anything else (other versions or algorithms, damaged
/// sizes) is an encryption DeckCraft doesn't read.
fn session(b: &[u8]) -> Result<Session, PptError> {
    let unsupported = || PptError::Encrypted;
    let (major, minor) = (u16_at(b, 0).ok_or_else(unsupported)?, u16_at(b, 2).ok_or_else(unsupported)?);
    if !(2..=4).contains(&major) || minor != 2 {
        return Err(unsupported());
    }
    let header_size = u32_at(b, 8).ok_or_else(unsupported)? as usize;
    if !(HEADER_FIXED..=MAX_HEADER).contains(&header_size) {
        return Err(unsupported());
    }
    let header = b.get(12..12 + header_size).ok_or_else(unsupported)?;
    let field = |at: usize| u32_at(header, at).ok_or_else(unsupported);
    let flags = field(0)?;
    let alg = field(8)?;
    let alg_hash = field(12)?;
    let key_bits = match field(16)? {
        0 => 40,
        k => k,
    };
    if flags & F_CRYPTO_API == 0 || alg != ALG_RC4 || !(alg_hash == ALG_SHA1 || alg_hash == 0) || !(40..=128).contains(&key_bits) || key_bits % 8 != 0
    {
        return Err(unsupported());
    }
    let v = b.get(12 + header_size..).ok_or_else(unsupported)?;
    if u32_at(v, 0) != Some(16) || u32_at(v, 36) != Some(20) {
        return Err(unsupported());
    }
    let take = |from: usize, to: usize| v.get(from..to).ok_or_else(unsupported);
    let mut s = Session { key_bits, salt: [0; 16], verifier: [0; 16], verifier_hash: [0; 20] };
    s.salt.copy_from_slice(take(4, 20)?);
    s.verifier.copy_from_slice(take(20, 36)?);
    s.verifier_hash.copy_from_slice(take(40, 60)?);
    Ok(s)
}

/// Does `password` open this session ([MS-OFFCRYPTO] 2.3.5.6)? The verifier and its hash are
/// decrypted with one block 0 keystream; the password is right when the hash matches.
fn check_password(s: &Session, password: &str) -> bool {
    let mut cipher = Rc4::new(&rc4_cryptoapi_key(password, &s.salt, s.key_bits, 0));
    let (mut verifier, mut hash) = (s.verifier, s.verifier_hash);
    cipher.apply(&mut verifier);
    cipher.apply(&mut hash);
    Sha1::digest(verifier).as_slice() == hash.as_slice()
}

/// The decrypted `PowerPoint Document` and `Pictures` streams.
pub(crate) struct Decrypted {
    pub document: Vec<u8>,
    pub pictures: Vec<u8>,
}

/// Decrypt an encrypted document with `password`; `Ok(None)` when it isn't encrypted.
pub(crate) fn decrypt(current_user: &[u8], document: &[u8], pictures: &[u8], password: &str) -> Result<Option<Decrypted>, PptError> {
    let (edit_at, marked) = doc::current_edit(current_user, document)?;
    let edits = doc::edits(document, edit_at);
    let Some(crypt_ref) = edits.crypt_ref else {
        // The token without a crypt session is an encryption this reader doesn't know.
        return if marked { Err(PptError::Encrypted) } else { Ok(None) };
    };
    let rec = edits.persist.get(&crypt_ref).and_then(|&o| Rec::at(document, o)).filter(|r| r.kind == rt::CRYPT_SESSION).ok_or(PptError::Encrypted)?;
    let s = session(rec.data)?;
    if !check_password(&s, password) {
        return Err(PptError::WrongPassword);
    }
    let mut out = document.to_vec();
    let budget = document.len().saturating_mul(WORK_FACTOR).saturating_add(1 << 16);
    let mut work = 0usize;
    let mut done = HashSet::new();
    let mut ids: Vec<(u32, usize)> = edits.persist.iter().map(|(&id, &o)| (id, o)).filter(|&(id, _)| id != crypt_ref).collect();
    ids.sort_unstable();
    for (id, at) in ids {
        if !done.insert(at) {
            continue;
        }
        // Decrypt from the cipher text, so one object never sees another's keystream.
        let plain = decrypt_object(document, at, &rc4_cryptoapi_key(password, &s.salt, s.key_bits, id));
        work = work.saturating_add(plain.len());
        if work > budget {
            return Err(PptError::Damaged("encrypted objects overlap".to_string()));
        }
        if let Some(dst) = out.get_mut(at..at.saturating_add(plain.len())) {
            dst.copy_from_slice(&plain);
        }
    }
    let mut pics = pictures.to_vec();
    let key = rc4_cryptoapi_key(password, &s.salt, s.key_bits, 0);
    let mut at = 0;
    while at < pics.len() {
        let n = crypt_record(&mut pics, at, &key, true);
        if n == 0 {
            break;
        }
        at = at.saturating_add(n);
    }
    Ok(Some(Decrypted { document: out, pictures: pics }))
}

/// A record header.
fn header(ver: u8, instance: u16, kind: u16, len: usize) -> Vec<u8> {
    let mut h = (u16::from(ver & 0xF) | (instance << 4)).to_le_bytes().to_vec();
    h.extend_from_slice(&kind.to_le_bytes());
    h.extend_from_slice(&(len as u32).to_le_bytes());
    h
}

/// A `CryptSession10Container` for RC4 CryptoAPI with `key_bits`, a verifier derived from the salt
/// and the verifier hash, both encrypted with the block 0 key.
fn crypt_session(password: &str, salt: [u8; 16], key_bits: u32) -> Vec<u8> {
    let mut verifier = [0u8; 16];
    let digest = Sha1::new().chain_update(b"verifier").chain_update(salt).finalize();
    for (v, d) in verifier.iter_mut().zip(digest.iter()) {
        *v = *d;
    }
    let mut hash = [0u8; 20];
    for (h, d) in hash.iter_mut().zip(Sha1::digest(verifier).iter()) {
        *h = *d;
    }
    let mut cipher = Rc4::new(&rc4_cryptoapi_key(password, &salt, key_bits, 0));
    cipher.apply(&mut verifier);
    cipher.apply(&mut hash);
    let le = |v: u32| v.to_le_bytes();
    // EncryptionHeader: flags, sizeExtra, algID, algIDHash, keySize, providerType (PROV_RSA_FULL),
    // two reserved fields and an empty, NUL-terminated CSP name.
    let head: Vec<u8> = [F_CRYPTO_API, 0, ALG_RC4, ALG_SHA1, key_bits, 1, 0, 0].iter().flat_map(|&v| le(v)).chain([0, 0]).collect();
    let mut body = vec![2, 0, 2, 0];
    body.extend_from_slice(&le(F_CRYPTO_API));
    body.extend_from_slice(&le(head.len() as u32));
    body.extend_from_slice(&head);
    body.extend_from_slice(&le(16));
    body.extend_from_slice(&salt);
    body.extend_from_slice(&verifier);
    body.extend_from_slice(&le(20));
    body.extend_from_slice(&hash);
    [header(0xF, 0, rt::CRYPT_SESSION, body.len()), body].concat()
}

/// Encrypt a document's streams with `password` (inverse of the import-side decryption).
///
/// A new edit is appended: the `CryptSession10Container` as a new persist object, a persist
/// directory naming it and a `UserEditAtom` whose `encryptSessionPersistIdRef` points at it. The
/// current user then names that edit with the encrypted header token. Streams without a readable
/// edit come back unchanged.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn encrypt_streams(
    current_user: &[u8],
    document: &[u8],
    pictures: &[u8],
    password: &str,
    salt: [u8; 16],
    key_bits: u32,
) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    let unchanged = || (current_user.to_vec(), document.to_vec(), pictures.to_vec());
    let Ok((edit_at, false)) = doc::current_edit(current_user, document) else { return unchanged() };
    let Some(old_edit) = Rec::at(document, edit_at) else { return unchanged() };
    let edits = doc::edits(document, edit_at);
    let seed = old_edit.u32(20).unwrap_or(0);
    let Some(crypt_id) = edits.persist.keys().copied().chain([seed]).max().and_then(|m| m.checked_add(1)).filter(|&id| id < 1 << 20) else {
        return unchanged();
    };
    let mut out = document.to_vec();
    let to32 = |v: usize| u32::try_from(v).ok();
    let (Some(old_edit_at), Some(crypt_at)) = (to32(edit_at), to32(out.len())) else { return unchanged() };
    out.extend_from_slice(&crypt_session(password, salt, key_bits));
    let Some(dir_at) = to32(out.len()) else { return unchanged() };
    let dir: Vec<u8> = [crypt_id | (1 << 20), crypt_at].iter().flat_map(|v| v.to_le_bytes()).collect();
    out.extend_from_slice(&header(0, 0, rt::PERSIST_DIRECTORY, dir.len()));
    out.extend_from_slice(&dir);
    let Some(new_edit_at) = to32(out.len()) else { return unchanged() };
    let mut edit = old_edit.data.get(..28).map(<[u8]>::to_vec).unwrap_or_default();
    edit.resize(28, 0);
    for (at, v) in [(8, old_edit_at), (12, dir_at), (20, crypt_id)] {
        if let Some(d) = edit.get_mut(at..at + 4) {
            d.copy_from_slice(&v.to_le_bytes());
        }
    }
    edit.extend_from_slice(&crypt_id.to_le_bytes());
    out.extend_from_slice(&header(0, 0, rt::USER_EDIT, edit.len()));
    out.extend_from_slice(&edit);
    let mut done = HashSet::new();
    for (&id, &at) in &edits.persist {
        if done.insert(at) {
            crypt_record(&mut out, at, &rc4_cryptoapi_key(password, &salt, key_bits, id), false);
        }
    }
    let mut cu = current_user.to_vec();
    for (at, v) in [(12, doc::ENCRYPTED_TOKEN), (16, new_edit_at)] {
        if let Some(d) = cu.get_mut(at..at + 4) {
            d.copy_from_slice(&v.to_le_bytes());
        }
    }
    let mut pics = pictures.to_vec();
    let key = rc4_cryptoapi_key(password, &salt, key_bits, 0);
    let mut at = 0;
    while at < pics.len() {
        let n = crypt_record(&mut pics, at, &key, false);
        if n == 0 {
            break;
        }
        at = at.saturating_add(n);
    }
    (cu, out, pics)
}
