//! EMR_EXTSELECTCLIPRGN carries its region in device units ([MS-EMF] 2.3.2.2), so a mapping that scales
//! logical units (a window ten times the viewport, as PowerPoint writes) does not shrink the clip and the
//! picture fills its frame. Clip rectangles of EMR_INTERSECTCLIPRECT stay logical.

use crate::{Item, parse};

fn h32(v: u32) -> Vec<u8> {
    v.to_le_bytes().to_vec()
}

fn e32(v: i32) -> Vec<u8> {
    v.to_le_bytes().to_vec()
}

fn cat(parts: Vec<Vec<u8>>) -> Vec<u8> {
    parts.concat()
}

/// One EMF record: type, size in bytes (payload padded to 4), payload.
fn erec(typ: u32, payload: &[u8]) -> Vec<u8> {
    let mut p = payload.to_vec();
    while !p.len().is_multiple_of(4) {
        p.push(0);
    }
    let mut v = typ.to_le_bytes().to_vec();
    v.extend(((8 + p.len()) as u32).to_le_bytes());
    v.extend(p);
    v
}

/// An EMF file with an 88-byte header (bounds in device units, frame in 0.01 mm), the records and EOF.
fn emf(records: &[Vec<u8>], bounds: [i32; 4]) -> Vec<u8> {
    let body: Vec<u8> = records.concat();
    let eof = erec(14, &[0; 12]);
    let total = 88 + body.len() + eof.len();
    let mut h = vec![0u8; 88];
    h[0..4].copy_from_slice(&1u32.to_le_bytes());
    h[4..8].copy_from_slice(&88u32.to_le_bytes());
    h[8..24].copy_from_slice(&bounds.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>());
    h[40..44].copy_from_slice(&0x464D_4520u32.to_le_bytes());
    h[44..48].copy_from_slice(&0x0001_0000u32.to_le_bytes());
    h[48..52].copy_from_slice(&(total as u32).to_le_bytes());
    h[52..56].copy_from_slice(&((records.len() + 1) as u32).to_le_bytes());
    h[56..58].copy_from_slice(&1u16.to_le_bytes());
    h[72..76].copy_from_slice(&1000i32.to_le_bytes());
    h[76..80].copy_from_slice(&500i32.to_le_bytes());
    h[80..84].copy_from_slice(&250i32.to_le_bytes());
    h[84..88].copy_from_slice(&125i32.to_le_bytes());
    let mut out = h;
    out.extend(body);
    out.extend(eof);
    out
}

fn rect(l: i32, t: i32, r: i32, b: i32) -> Vec<u8> {
    cat(vec![e32(l), e32(t), e32(r), e32(b)])
}

/// EMR_EXTSELECTCLIPRGN, RGN_COPY, one rectangle (RGNDATAHEADER + one RECTL).
fn select_region(r: [i32; 4]) -> Vec<u8> {
    let data = cat(vec![h32(32), h32(1), h32(1), h32(16), rect(r[0], r[1], r[2], r[3]), rect(r[0], r[1], r[2], r[3])]);
    erec(75, &cat(vec![h32(data.len() as u32), h32(5), data]))
}

/// MM_ANISOTROPIC with a 500 x 200 window on a 50 x 20 viewport: ten logical units per device unit.
fn tenfold() -> Vec<Vec<u8>> {
    vec![erec(17, &h32(8)), erec(9, &cat(vec![e32(500), e32(200)])), erec(11, &cat(vec![e32(50), e32(20)]))]
}

fn region(item: &Item) -> Option<&[[f32; 4]]> {
    match item {
        Item::Path { region, .. } | Item::Bitmap { region, .. } | Item::Pattern { region, .. } => region.as_deref(),
        Item::Text(t) => t.region.as_deref(),
        Item::Clipped { .. } => None,
    }
}

#[test]
fn a_clip_region_is_in_device_units_under_a_scaling_map() {
    let mut recs = tenfold();
    recs.push(select_region([0, 0, 50, 20]));
    recs.push(erec(43, &rect(0, 0, 500, 200)));
    let p = parse(&emf(&recs, [0, 0, 50, 20])).expect("parses");
    assert_eq!(p.items.len(), 1);
    assert_eq!(region(&p.items[0]), Some(&[[0.0, 0.0, 50.0, 20.0]][..]), "the region covers the whole device bounds");
}

#[test]
fn a_clip_region_under_identity_mapping_is_unchanged() {
    let recs = vec![select_region([0, 0, 10, 20]), erec(43, &rect(0, 0, 50, 20))];
    let p = parse(&emf(&recs, [0, 0, 50, 20])).expect("parses");
    assert_eq!(region(&p.items[0]), Some(&[[0.0, 0.0, 10.0, 20.0]][..]));
}

#[test]
fn intersect_clip_rect_stays_logical_under_a_scaling_map() {
    let mut recs = tenfold();
    recs.push(erec(30, &rect(0, 0, 250, 200)));
    recs.push(erec(43, &rect(0, 0, 500, 200)));
    let p = parse(&emf(&recs, [0, 0, 50, 20])).expect("parses");
    assert_eq!(region(&p.items[0]), Some(&[[0.0, 0.0, 25.0, 20.0]][..]));
}
