//! Damaged PNGs that PowerPoint still draws: wrong chunk CRCs, a wrong zlib Adler-32, unknown row
//! filter bytes and a short stream are repaired instead of refused (see the task spec; PNG = ISO/IEC 15948).
#![allow(clippy::unwrap_used)]

fn crc32(data: &[u8]) -> u32 {
    let mut c = 0xFFFF_FFFFu32;
    for &b in data {
        c ^= u32::from(b);
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
        }
    }
    !c
}

fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for &x in data {
        a = (a + u32::from(x)) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

fn chunk(kind: &[u8; 4], data: &[u8], good_crc: bool) -> Vec<u8> {
    let mut out = u32::try_from(data.len()).unwrap().to_be_bytes().to_vec();
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let crc = crc32(&[&kind[..], data].concat());
    out.extend_from_slice(&(if good_crc { crc } else { crc ^ 0x5A5A }).to_be_bytes());
    out
}

/// A zlib stream with one stored deflate block holding `raw`.
fn zlib_stored(raw: &[u8], good_adler: bool) -> Vec<u8> {
    let n = u16::try_from(raw.len()).unwrap();
    let mut z = vec![0x78, 0x01, 0x01];
    z.extend_from_slice(&n.to_le_bytes());
    z.extend_from_slice(&(!n).to_le_bytes());
    z.extend_from_slice(raw);
    let a = adler32(raw);
    z.extend_from_slice(&(if good_adler { a } else { a ^ 0x1234 }).to_be_bytes());
    z
}

/// A 3 x 2 RGB 8-bit PNG from the given filtered scanlines, as a zlib stream (maybe cut to `keep` bytes).
fn png(raw: &[u8], good_crc: bool, good_adler: bool, keep: Option<usize>) -> Vec<u8> {
    let mut ihdr = 3u32.to_be_bytes().to_vec();
    ihdr.extend(2u32.to_be_bytes());
    ihdr.extend([8, 2, 0, 0, 0]);
    let mut z = zlib_stored(raw, good_adler);
    if let Some(k) = keep {
        z.truncate(k);
    }
    let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    out.extend(chunk(b"IHDR", &ihdr, true));
    out.extend(chunk(b"IDAT", &z, good_crc));
    out.extend(chunk(b"IEND", &[], true));
    out
}

const ROW1: [u8; 9] = [255, 0, 0, 0, 255, 0, 0, 0, 255];
const ROW2: [u8; 9] = [10, 20, 30, 40, 50, 60, 70, 80, 90];

fn rows(f1: u8, f2: u8) -> Vec<u8> {
    [&[f1][..], &ROW1, &[f2], &ROW2].concat()
}

fn pixels(bytes: &[u8]) -> Vec<[u8; 4]> {
    let img = deckcraft_render::decode_image(bytes).expect("decodes");
    assert_eq!((img.width(), img.height()), (3, 2));
    img.pixels().map(|p| p.0).collect()
}

fn rgba(row: &[u8]) -> Vec<[u8; 4]> {
    row.chunks(3).map(|c| [c[0], c[1], c[2], 255]).collect()
}

#[test]
fn an_intact_png_decodes() {
    assert_eq!(pixels(&png(&rows(0, 0), true, true, None)), [rgba(&ROW1), rgba(&ROW2)].concat());
}

#[test]
fn a_wrong_chunk_crc_is_ignored() {
    assert_eq!(pixels(&png(&rows(0, 0), false, true, None)), [rgba(&ROW1), rgba(&ROW2)].concat());
}

#[test]
fn a_wrong_adler32_is_ignored() {
    assert_eq!(pixels(&png(&rows(0, 0), true, false, None)), [rgba(&ROW1), rgba(&ROW2)].concat());
}

#[test]
fn an_unknown_filter_byte_is_read_as_none() {
    assert_eq!(pixels(&png(&rows(0, 7), false, false, None)), [rgba(&ROW1), rgba(&ROW2)].concat());
}

#[test]
fn a_short_stream_leaves_the_missing_row_zero() {
    // zlib header (2) + block header (5) + row 1 (10 bytes): row 2 is missing.
    let px = pixels(&png(&rows(0, 0), true, true, Some(2 + 5 + 10)));
    assert_eq!(&px[..3], &rgba(&ROW1)[..]);
    assert!(px[3..].iter().all(|p| p[..3] == [0, 0, 0]), "{px:?}");
}
