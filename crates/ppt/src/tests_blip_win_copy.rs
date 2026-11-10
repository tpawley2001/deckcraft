//! A blip store entry whose `foDelay` points at the Macintosh (PICT) copy of a picture uses the
//! Windows copy its `btWin32` and `rgbUid` name ([MS-ODRAW] 2.2.32), like PowerPoint for Windows.
//! Registered from tests.rs.

use crate::blip::Store;
use crate::doc::rt;
use crate::record::Rec;
use crate::record::build::{atom, container};

const WIN_UID: [u8; 16] = [0x11; 16];
const MAC_UID: [u8; 16] = [0x22; 16];

/// A WMF blip (instance 0x216, one UID) holding `wmf` stored (not deflated).
fn wmf_blip(uid: [u8; 16], wmf: &[u8]) -> Vec<u8> {
    let mut header = vec![0u8; 34];
    header[..4].copy_from_slice(&(wmf.len() as u32).to_le_bytes());
    header[28..32].copy_from_slice(&(wmf.len() as u32).to_le_bytes());
    header[32] = 0xFE; // not compressed
    header[33] = 0xFE;
    atom(0xF01B, 0x216, &[&uid[..], &header, wmf].concat())
}

/// A PICT blip (instance 0x542, one UID) with a vector body nothing can draw.
fn pict_blip(uid: [u8; 16]) -> Vec<u8> {
    let body = vec![0u8; 64];
    let mut header = vec![0u8; 34];
    header[..4].copy_from_slice(&(body.len() as u32).to_le_bytes());
    header[28..32].copy_from_slice(&(body.len() as u32).to_le_bytes());
    header[32] = 0xFE;
    header[33] = 0xFE;
    atom(0xF01C, 0x542, &[&uid[..], &header, &body].concat())
}

/// One FBSE: btWin32, btMacOS, rgbUid, tag, size, cRef 1, foDelay.
fn fbse(win: u8, mac: u8, uid: [u8; 16], size: usize, fo: usize) -> Vec<u8> {
    let mut f = vec![0u8; 36];
    f[0] = win;
    f[1] = mac;
    f[2..18].copy_from_slice(&uid);
    f[20..24].copy_from_slice(&(size as u32).to_le_bytes());
    f[24..28].copy_from_slice(&1u32.to_le_bytes());
    f[28..32].copy_from_slice(&(fo as u32).to_le_bytes());
    atom(rt::FBSE, u16::from(win), &f)
}

fn dgg(entries: &[Vec<u8>]) -> Vec<u8> {
    container(rt::DGG_CONTAINER, 0, &[container(rt::BSTORE, entries.len() as u16, entries)])
}

const WMF: &[u8] = b"\x01\x00\x09\x00\x00\x03 the windows copy";

#[test]
fn mac_copy_at_fo_delay_takes_the_windows_copy_by_uid() {
    let win = wmf_blip(WIN_UID, WMF);
    let mac = pict_blip(MAC_UID);
    let pictures = [win.clone(), mac.clone()].concat();
    let d = dgg(&[fbse(3, 4, WIN_UID, mac.len(), win.len())]);
    let mut store = Store::new(Rec::at(&d, 0), &pictures);
    let p = store.take(0).expect("the WMF copy");
    assert_eq!((p.ext, p.data.as_slice()), ("wmf", WMF));
}

#[test]
fn windows_copy_after_the_mac_copy_is_found_too() {
    let mac = pict_blip(MAC_UID);
    let win = wmf_blip(WIN_UID, WMF);
    let pictures = [mac.clone(), win].concat();
    let d = dgg(&[fbse(3, 4, WIN_UID, mac.len(), 0)]);
    let p = Store::new(Rec::at(&d, 0), &pictures).take(0).expect("the WMF copy");
    assert_eq!(p.ext, "wmf");
}

#[test]
fn no_windows_copy_with_that_uid_keeps_the_fo_delay_blip() {
    let other = wmf_blip([0x33; 16], WMF);
    let mac = pict_blip(MAC_UID);
    let pictures = [other.clone(), mac.clone()].concat();
    let d = dgg(&[fbse(3, 4, WIN_UID, mac.len(), other.len())]);
    // The PICT has no bitmap inside: no picture, exactly as before.
    assert!(Store::new(Rec::at(&d, 0), &pictures).take(0).is_none());
}

#[test]
fn a_matching_type_at_fo_delay_is_used_as_is() {
    let first = wmf_blip(WIN_UID, b"\x01\x00\x09\x00\x00\x03 first");
    let second = wmf_blip(WIN_UID, WMF);
    let pictures = [first.clone(), second.clone()].concat();
    let d = dgg(&[fbse(3, 4, WIN_UID, second.len(), first.len())]);
    let p = Store::new(Rec::at(&d, 0), &pictures).take(0).unwrap();
    assert_eq!(p.data.as_slice(), WMF);
}

#[test]
fn truncated_pictures_stream_is_no_panic() {
    let mac = pict_blip(MAC_UID);
    let mut pictures = mac.clone();
    pictures.extend_from_slice(&[0x00, 0x00, 0x1B, 0xF0, 0xFF, 0xFF]); // a header cut short
    let d = dgg(&[fbse(3, 4, WIN_UID, mac.len(), 0)]);
    assert!(Store::new(Rec::at(&d, 0), &pictures).take(0).is_none());
}
