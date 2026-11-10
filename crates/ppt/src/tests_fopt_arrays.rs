//! `OfficeArtFOPT` array properties ([MS-ODRAW] 2.2.8 IMsoArray) whose complex length leaves out
//! the 6-byte array header, as PowerPoint 97-2003 writes `pVertices`: the whole array is read and
//! the complex properties after it stay aligned.
#![allow(clippy::unwrap_used)]

use super::{Props, prop};
use crate::doc::rt;
use crate::record::Rec;
use crate::record::build::atom;

/// An FOPT atom: `entries` (id, op) then `complex` bytes.
fn fopt(entries: &[(u16, u32)], complex: &[u8]) -> Vec<u8> {
    let mut b = vec![];
    for (id, op) in entries {
        b.extend_from_slice(&id.to_le_bytes());
        b.extend_from_slice(&op.to_le_bytes());
    }
    b.extend_from_slice(complex);
    atom(rt::FOPT, u16::try_from(entries.len()).unwrap(), &b)
}

fn read(bytes: &[u8]) -> Props<'_> {
    let rec = Rec::at(bytes, 0).unwrap();
    let mut p = Props::default();
    p.add_table(&rec);
    p
}

/// The vertices (5268,0) (0,0) (0,2976) of a real master frame line, `cbElem` 0xFFF0.
fn vertices() -> Vec<u8> {
    let mut v = vec![3, 0, 3, 0, 0xF0, 0xFF];
    for (x, y) in [(5268i16, 0i16), (0, 0), (0, 2976)] {
        v.extend_from_slice(&x.to_le_bytes());
        v.extend_from_slice(&y.to_le_bytes());
    }
    v
}

/// moveTo, escape, lineTo 1, escape, lineTo 1, escape, end (2-byte elements, header counted).
fn segments() -> Vec<u8> {
    let mut v = vec![7, 0, 7, 0, 2, 0];
    for s in [0x4000u16, 0xB000, 0x0001, 0xB000, 0x0001, 0xB000, 0x8000] {
        v.extend_from_slice(&s.to_le_bytes());
    }
    v
}

fn name() -> Vec<u8> {
    "Frame\0".encode_utf16().flat_map(u16::to_le_bytes).collect()
}

fn points(p: &Props) -> Vec<(i16, i16)> {
    let (size, b) = p.array(prop::VERTICES).unwrap();
    assert_eq!(size, 4);
    b.as_chunks::<4>().0.iter().map(|c| (i16::from_le_bytes([c[0], c[1]]), i16::from_le_bytes([c[2], c[3]]))).collect()
}

fn segs(p: &Props) -> Vec<u16> {
    let (size, b) = p.array(prop::SEGMENT_INFO).unwrap();
    assert_eq!(size, 2);
    b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect()
}

/// PowerPoint's encoding: pVertices op 12 (= 3 x 4, header not counted), pSegmentInfo op 20
/// (header counted), then the shape name.
#[test]
fn header_excluded_vertices_read_whole_and_keep_later_props_aligned() {
    let (v, s, n) = (vertices(), segments(), name());
    let bytes = fopt(
        &[(0x8000 | prop::VERTICES, 12), (0x8000 | prop::SEGMENT_INFO, s.len() as u32), (0x8000 | prop::NAME, n.len() as u32)],
        &[v, s, n].concat(),
    );
    let p = read(&bytes);
    assert_eq!(points(&p), vec![(5268, 0), (0, 0), (0, 2976)]);
    assert_eq!(segs(&p), vec![0x4000, 0xB000, 0x0001, 0xB000, 0x0001, 0xB000, 0x8000]);
    assert_eq!(p.string(prop::NAME).as_deref(), Some("Frame"));
}

/// The header-counted encoding keeps working.
#[test]
fn header_counted_vertices_still_read() {
    let (v, s, n) = (vertices(), segments(), name());
    let bytes = fopt(
        &[(0x8000 | prop::VERTICES, v.len() as u32), (0x8000 | prop::SEGMENT_INFO, s.len() as u32), (0x8000 | prop::NAME, n.len() as u32)],
        &[v, s, n].concat(),
    );
    let p = read(&bytes);
    assert_eq!(points(&p), vec![(5268, 0), (0, 0), (0, 2976)]);
    assert_eq!(segs(&p).len(), 7);
    assert_eq!(p.string(prop::NAME).as_deref(), Some("Frame"));
}

/// Segment info written header-excluded too (op 14 = 7 x 2).
#[test]
fn header_excluded_segments() {
    let (v, s, n) = (vertices(), segments(), name());
    let bytes = fopt(&[(0x8000 | prop::VERTICES, 12), (0x8000 | prop::SEGMENT_INFO, 14), (0x8000 | prop::NAME, n.len() as u32)], &[v, s, n].concat());
    let p = read(&bytes);
    assert_eq!(points(&p).len(), 3);
    assert_eq!(segs(&p), vec![0x4000, 0xB000, 0x0001, 0xB000, 0x0001, 0xB000, 0x8000]);
    assert_eq!(p.string(prop::NAME).as_deref(), Some("Frame"));
}

/// A non-array complex property whose length happens to look like an array is not re-sized, and an
/// empty (op 0) array consumes nothing.
#[test]
fn non_arrays_and_empty_arrays_unchanged() {
    // A name whose first six bytes read as nElems 2, cbElem 2 ("\u{2}\u{2}\u{2}" ...) and op 4.
    let odd: Vec<u8> = [2u16, 2, 2, 0].iter().flat_map(|u| u.to_le_bytes()).collect();
    let n = name();
    let bytes = fopt(&[(0x8000 | prop::VERTICES, 0), (0x8000 | prop::DESCRIPTION, 8), (0x8000 | prop::NAME, n.len() as u32)], &[odd, n].concat());
    let p = read(&bytes);
    assert!(p.array(prop::VERTICES).is_none());
    assert_eq!(p.string(prop::NAME).as_deref(), Some("Frame"));
}

/// A header-excluded array at the end of a truncated record is clamped, never read past the end.
#[test]
fn truncated_record_is_clamped() {
    let mut v = vertices();
    v.truncate(14); // header + 2 points
    let bytes = fopt(&[(0x8000 | prop::VERTICES, 12)], &v);
    let p = read(&bytes);
    assert!(points(&p).len() <= 2);
}
