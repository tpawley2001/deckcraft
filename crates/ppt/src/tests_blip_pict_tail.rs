//! A two-UID PICT blip (instance 0x543) can carry a Windows copy of the picture after the PICT
//! data: a u16 record instance (0x216 WMF, 0x3D4 EMF), a second `OfficeArtMetafileHeader`
//! ([MS-ODRAW] 2.2.31) and the metafile. PowerPoint for Windows draws that copy.
//! Registered from tests.rs.

use crate::blip::decode;
use crate::record::Rec;
use crate::record::build::atom;

const LIMIT: usize = 1 << 20;
const WMF: &[u8] = b"\x01\x00\x09\x00\x00\x03 the windows copy of the figure";
const EMF: &[u8] = b"\x01\x00\x00\x00\x6c\x00\x00\x00 an enhanced metafile copy";

/// A 34-byte metafile header: cbSize, rcBounds (0, 0, 216, 216), ptSize 3 in x 3 in (EMU),
/// cbSave, compression (0 = deflate), filter 0xFE.
fn header(size: usize, saved: usize) -> Vec<u8> {
    let mut h = vec![0u8; 34];
    h[..4].copy_from_slice(&(size as u32).to_le_bytes());
    h[12..16].copy_from_slice(&216i32.to_le_bytes());
    h[16..20].copy_from_slice(&216i32.to_le_bytes());
    h[20..24].copy_from_slice(&2_743_200i32.to_le_bytes());
    h[24..28].copy_from_slice(&2_743_200i32.to_le_bytes());
    h[28..32].copy_from_slice(&(saved as u32).to_le_bytes());
    h[32] = 0;
    h[33] = 0xFE;
    h
}

/// A PICT body that draws nothing (version 2 header only).
fn pict() -> Vec<u8> {
    let mut p = vec![0u8; 10];
    p[6..8].copy_from_slice(&216u16.to_be_bytes());
    p[8..10].copy_from_slice(&216u16.to_be_bytes());
    p.extend_from_slice(&[0x00, 0x11, 0x02, 0xFF, 0x00, 0xFF]);
    p
}

/// Two UIDs, the PICT header + `pict_z` (the saved PICT bytes, `pict_size` inflated), then `tail`.
fn pict_blip(instance: u16, pict_size: usize, pict_z: &[u8], tail: &[u8]) -> Vec<u8> {
    let uids = if instance == 0x543 { 32 } else { 16 };
    let body = [&vec![0x5A; uids][..], &header(pict_size, pict_z.len()), pict_z, tail].concat();
    atom(0xF01C, instance, &body)
}

/// The Windows copy tail: instance, header, deflated metafile.
fn tail(instance: u16, metafile: &[u8]) -> Vec<u8> {
    let z = miniz_oxide::deflate::compress_to_vec_zlib(metafile, 6);
    [&instance.to_le_bytes()[..], &header(metafile.len(), z.len()), &z].concat()
}

fn good_pict() -> (usize, Vec<u8>) {
    let p = pict();
    (p.len(), miniz_oxide::deflate::compress_to_vec_zlib(&p, 6))
}

fn decoded(bytes: &[u8]) -> Option<(&'static str, &'static str, Vec<u8>)> {
    decode(&Rec::at(bytes, 0).expect("record"), LIMIT).map(|p| (p.ext, p.content_type, p.data))
}

fn u16_at(d: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([d[at], d[at + 1]])
}

#[test]
fn wmf_tail_is_the_picture_with_a_placeable_header() {
    let (n, z) = good_pict();
    let blip = pict_blip(0x543, n, &z, &tail(0x216, WMF));
    let (ext, ct, data) = decoded(&blip).expect("the WMF copy");
    assert_eq!((ext, ct), ("wmf", "image/x-wmf"));
    assert_eq!(&data[..4], &[0xD7, 0xCD, 0xC6, 0x9A], "Aldus placeable key");
    // Bounds 0,0,216,216 from the tail's header; Inch = 216 * 914400 / 2743200 = 72.
    assert_eq!([u16_at(&data, 6), u16_at(&data, 8), u16_at(&data, 10), u16_at(&data, 12)], [0, 0, 216, 216]);
    assert_eq!(u16_at(&data, 14), 72);
    assert_eq!(&data[22..], WMF);
}

#[test]
fn emf_tail_is_the_picture() {
    let (n, z) = good_pict();
    let blip = pict_blip(0x543, n, &z, &tail(0x3D4, EMF));
    assert_eq!(decoded(&blip), Some(("emf", "image/x-emf", EMF.to_vec())));
}

#[test]
fn damaged_pict_stream_still_draws_the_windows_copy() {
    let n = 4028;
    let damaged: Vec<u8> = [&[0x78, 0x9C][..], &[0xFF; 40]].concat();
    let blip = pict_blip(0x543, n, &damaged, &tail(0x216, WMF));
    let (ext, _, data) = decoded(&blip).expect("the WMF copy");
    assert_eq!(ext, "wmf");
    assert_eq!(&data[22..], WMF);
}

#[test]
fn damaged_tail_falls_back_to_the_pict() {
    let (n, z) = good_pict();
    let mut bad = tail(0x216, WMF);
    let at = 2 + 34;
    bad.truncate(at + 4);
    bad.extend_from_slice(&[0xFF; 40]);
    let with = pict_blip(0x543, n, &z, &bad);
    let without = pict_blip(0x543, n, &z, &[]);
    assert_eq!(decoded(&with), decoded(&without));
}

#[test]
fn unknown_tail_instance_is_ignored() {
    let (n, z) = good_pict();
    let with = pict_blip(0x543, n, &z, &tail(0x46A, WMF));
    let without = pict_blip(0x543, n, &z, &[]);
    assert_eq!(decoded(&with), decoded(&without));
}

#[test]
fn one_uid_pict_keeps_its_blank_box() {
    let (n, z) = good_pict();
    let with = pict_blip(0x542, n, &z, &tail(0x216, WMF));
    let without = pict_blip(0x542, n, &z, &[]);
    assert_eq!(decoded(&with), decoded(&without));
}

#[test]
fn tail_over_the_limit_is_not_used() {
    let (n, z) = good_pict();
    let big = [WMF, &vec![0u8; 4096]].concat();
    let blip = pict_blip(0x543, n, &z, &tail(0x216, &big));
    let r = decode(&Rec::at(&blip, 0).expect("record"), 1024);
    assert!(r.is_none_or(|p| p.data.len() <= 1024 && p.ext != "wmf"));
}

#[test]
fn huge_cb_save_does_not_panic() {
    let mut blip = pict_blip(0x543, 10, &[0u8; 8], &tail(0x216, WMF));
    // cbSave of the PICT header (record header 8 + uids 32 + 28).
    blip[8 + 32 + 28..8 + 32 + 32].copy_from_slice(&u32::MAX.to_le_bytes());
    let _ = decoded(&blip);
}
