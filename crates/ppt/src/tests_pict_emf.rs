//! Vector PICT to EMF: each opcode family, text decoding, and the EMF read back by
//! `deckcraft-metafile`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use deckcraft_metafile::{Item, Seg, VAlign};

use crate::pict::to_picture;
use crate::record::Rec;

fn be16(v: &mut Vec<u8>, x: u16) {
    v.extend_from_slice(&x.to_be_bytes());
}
fn rect(v: &mut Vec<u8>, top: i16, left: i16, bottom: i16, right: i16) {
    for x in [top, left, bottom, right] {
        v.extend_from_slice(&x.to_be_bytes());
    }
}
fn op(v: &mut Vec<u8>, code: u16, data: &[u8]) {
    if v.len() % 2 == 1 {
        v.push(0);
    }
    be16(v, code);
    v.extend_from_slice(data);
}

/// A version 2 PICT whose frame is (top, left) .. (top + h, left + w), with `body` opcodes.
fn pict_at(top: i16, left: i16, w: i16, h: i16, body: impl FnOnce(&mut Vec<u8>)) -> Vec<u8> {
    let mut v = vec![];
    be16(&mut v, 0);
    rect(&mut v, top, left, top + h, left + w);
    be16(&mut v, 0x0011);
    be16(&mut v, 0x02FF);
    be16(&mut v, 0x0C00);
    v.extend_from_slice(&[0; 24]);
    body(&mut v);
    op(&mut v, 0x00FF, &[]);
    v
}

fn pict(w: i16, h: i16, body: impl FnOnce(&mut Vec<u8>)) -> Vec<u8> {
    pict_at(0, 0, w, h, body)
}

fn rgb(v: &mut Vec<u8>, code: u16, r: u16, g: u16, b: u16) {
    op(v, code, &[]);
    for c in [r, g, b] {
        be16(v, c);
    }
}

fn emf(p: &[u8]) -> Vec<u8> {
    let pic = to_picture(p).expect("a picture");
    assert_eq!((pic.ext, pic.content_type), ("emf", "image/x-emf"));
    pic.data
}

/// Every EMF record type, in order.
fn kinds(emf: &[u8]) -> Vec<u32> {
    let mut out = vec![];
    let mut at = 0;
    while at + 8 <= emf.len() {
        out.push(u32::from_le_bytes(emf[at..at + 4].try_into().unwrap()));
        at += u32::from_le_bytes(emf[at + 4..at + 8].try_into().unwrap()) as usize;
    }
    assert_eq!(at, emf.len());
    out
}

fn record(emf: &[u8], kind: u32) -> &[u8] {
    let mut at = 0;
    while at + 8 <= emf.len() {
        let k = u32::from_le_bytes(emf[at..at + 4].try_into().unwrap());
        let size = u32::from_le_bytes(emf[at + 4..at + 8].try_into().unwrap()) as usize;
        if k == kind {
            return &emf[at..at + size];
        }
        at += size;
    }
    panic!("no record {kind}");
}

fn i32_at(r: &[u8], at: usize) -> i32 {
    i32::from_le_bytes(r[at..at + 4].try_into().unwrap())
}

fn parsed(p: &[u8]) -> deckcraft_metafile::Picture {
    deckcraft_metafile::parse(&emf(p)).expect("deckcraft-metafile reads the EMF")
}

fn paths(p: &deckcraft_metafile::Picture) -> Vec<(Option<[u8; 4]>, Option<([u8; 4], f32)>, [f32; 4])> {
    p.items
        .iter()
        .filter_map(|i| match i {
            Item::Path { segs, fill, stroke, .. } => Some((*fill, *stroke, bbox(segs))),
            _ => None,
        })
        .collect()
}

fn bbox(segs: &[Seg]) -> [f32; 4] {
    let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    let mut add = |x: f32, y: f32| {
        b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
    };
    for s in segs {
        match *s {
            Seg::Move(x, y) | Seg::Line(x, y) => add(x, y),
            Seg::Cubic(a, b2, c, d, x, y) => {
                add(a, b2);
                add(c, d);
                add(x, y);
            }
            Seg::Close => {}
        }
    }
    b
}

fn texts(p: &deckcraft_metafile::Picture) -> Vec<&deckcraft_metafile::Text> {
    p.items
        .iter()
        .filter_map(|i| match i {
            Item::Text(t) => Some(&**t),
            _ => None,
        })
        .collect()
}

const RED: [u8; 4] = [255, 0, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];
const WHITE: [u8; 4] = [255, 255, 255, 255];
const BLACK: [u8; 4] = [0, 0, 0, 255];

fn close(a: [f32; 4], b: [f32; 4]) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1.01)
}

#[test]
fn header_gives_the_frame_at_72_dpi() {
    let e = emf(&pict(100, 50, |v| {
        op(v, 0x0031, &[]);
        rect(v, 0, 0, 10, 10);
    }));
    let h = record(&e, 1);
    assert_eq!([i32_at(h, 8), i32_at(h, 12), i32_at(h, 16), i32_at(h, 20)], [0, 0, 99, 49]);
    assert_eq!([i32_at(h, 24), i32_at(h, 28), i32_at(h, 32), i32_at(h, 36)], [0, 0, 3528, 1764]);
    assert_eq!(i32_at(h, 48) as usize, e.len(), "nBytes");
    assert_eq!(i32_at(h, 52) as usize, kinds(&e).len(), "nRecords");
    assert_eq!(i32_at(record(&e, 17), 8), 1, "MM_TEXT");
    let p = deckcraft_metafile::parse(&e).unwrap();
    assert!((p.width - 100.0).abs() < 0.1 && (p.height - 50.0).abs() < 0.1, "{} x {}", p.width, p.height);
}

#[test]
fn rects_paint_erase_fill_and_frame() {
    let p = parsed(&pict_at(100, 200, 100, 100, |v| {
        rgb(v, 0x001A, 0xFFFF, 0, 0);
        rgb(v, 0x001B, 0, 0, 0xFFFF);
        op(v, 0x0031, &[]); // paintRect: fg
        rect(v, 110, 210, 120, 230);
        op(v, 0x0032, &[]); // eraseRect: bg
        rect(v, 130, 210, 140, 230);
        op(v, 0x0034, &[]); // fillRect: fg
        rect(v, 150, 210, 160, 230);
        op(v, 0x0039, &[]); // paintSameRect
        op(v, 0x0030, &[]); // frameRect
        rect(v, 170, 210, 180, 230);
        op(v, 0x0033, &[]); // invertRect: left out
        rect(v, 100, 200, 200, 300);
    }));
    let ps = paths(&p);
    assert_eq!(ps.len(), 5, "{ps:?}");
    assert_eq!(ps[0].0, Some(RED));
    assert!(close(ps[0].2, [10.0, 10.0, 30.0, 20.0]), "relative to the frame: {:?}", ps[0].2);
    assert_eq!(ps[1].0, Some(BLUE));
    assert_eq!(ps[2].0, Some(RED));
    assert!(close(ps[3].2, [10.0, 50.0, 30.0, 60.0]), "same rect: {:?}", ps[3].2);
    assert_eq!(ps[4].0, None);
    assert_eq!(ps[4].1.map(|s| s.0), Some(RED));
}

#[test]
fn lines_of_every_form() {
    let e = emf(&pict(100, 100, |v| {
        op(v, 0x0007, &[0, 2, 0, 2]); // PnSize 2x2
        op(v, 0x0020, &[]);
        rect(v, 10, 10, 10, 50); // from (v10, h10) to (v10, h50)
        op(v, 0x0021, &[]);
        be16(v, 40);
        be16(v, 50); // LineFrom (v40, h50)
        op(v, 0x0022, &[]);
        be16(v, 60);
        be16(v, 5);
        v.extend_from_slice(&[10, 0xFB]); // ShortLine from (v60, h5) by dh 10, dv -5
        op(v, 0x0023, &[0, 0]); // ShortLineFrom by 0, 0: a dot
    }));
    let k = kinds(&e);
    assert_eq!(k.iter().filter(|&&k| k == 27).count(), 3, "three MOVETOEX");
    assert_eq!(k.iter().filter(|&&k| k == 54).count(), 3, "three LINETO");
    let pen = record(&e, 38);
    assert_eq!(i32_at(pen, 16), 2, "pen width");
    // The pen hangs below-right: the path is offset by half the pen.
    let m = record(&e, 27);
    assert_eq!([i32_at(m, 8), i32_at(m, 12)], [11, 11]);
    let p = deckcraft_metafile::parse(&e).unwrap();
    let ps = paths(&p);
    assert_eq!(ps.len(), 4, "{ps:?}");
    assert!(close(ps[3].2, [15.0, 55.0, 17.0, 57.0]), "the dot is the pen's rectangle at (15, 55): {:?}", ps[3].2);
}

#[test]
fn pen_pattern_of_zeros_draws_in_the_background_colour() {
    let p = parsed(&pict(50, 50, |v| {
        rgb(v, 0x001A, 0xFFFF, 0, 0);
        op(v, 0x0009, &[0; 8]);
        op(v, 0x0020, &[]);
        rect(v, 5, 5, 5, 40);
    }));
    assert_eq!(paths(&p)[0].1.map(|s| s.0), Some(WHITE));
}

#[test]
fn zero_pen_draws_no_outline() {
    let e = emf(&pict(50, 50, |v| {
        op(v, 0x0031, &[]);
        rect(v, 0, 0, 5, 5);
        op(v, 0x0007, &[0; 4]);
        op(v, 0x0030, &[]);
        rect(v, 10, 10, 20, 20);
    }));
    assert_eq!(kinds(&e).iter().filter(|&&k| k == 43).count(), 1);
}

#[test]
fn round_rects_ovals_and_arcs() {
    let e = emf(&pict(100, 100, |v| {
        op(v, 0x000B, &[0, 6, 0, 8]); // OvSize v6 h8
        op(v, 0x0041, &[]);
        rect(v, 0, 0, 20, 40);
        op(v, 0x0048, &[]); // frameSameRRect
        op(v, 0x0051, &[]);
        rect(v, 30, 0, 50, 40);
        op(v, 0x0058, &[]); // frameSameOval
        op(v, 0x0060, &[]); // frameArc 0..90 (12 to 3 o'clock)
        rect(v, 60, 0, 100, 40);
        be16(v, 0);
        be16(v, 90);
        op(v, 0x0069, &[0, 0, 0, 90]); // paintSameArc
    }));
    let k = kinds(&e);
    assert_eq!(k.iter().filter(|&&k| k == 44).count(), 2, "ROUNDRECT");
    assert_eq!(k.iter().filter(|&&k| k == 42).count(), 2, "ELLIPSE");
    assert_eq!(k.iter().filter(|&&k| k == 45).count(), 1, "ARC");
    assert_eq!(k.iter().filter(|&&k| k == 47).count(), 1, "PIE");
    let rr = record(&e, 44);
    assert_eq!([i32_at(rr, 24), i32_at(rr, 28)], [8, 6], "corner size");
    // Counter-clockwise from 3 o'clock to 12 o'clock.
    let arc = record(&e, 45);
    let (start, end) = ((i32_at(arc, 24), i32_at(arc, 28)), (i32_at(arc, 32), i32_at(arc, 36)));
    assert!(start.0 > 20 && (start.1 - 80).abs() <= 1, "start {start:?}");
    assert!((end.0 - 20).abs() <= 1 && end.1 < 80, "end {end:?}");
    let p = deckcraft_metafile::parse(&e).unwrap();
    assert_eq!(paths(&p).len(), 6);
}

#[test]
fn polygons_fill_and_frame() {
    let poly = |v: &mut Vec<u8>, code: u16| {
        op(v, code, &[]);
        be16(v, 10 + 3 * 4);
        rect(v, 0, 0, 40, 40);
        for (y, x) in [(0i16, 0i16), (0, 40), (40, 20)] {
            v.extend_from_slice(&y.to_be_bytes());
            v.extend_from_slice(&x.to_be_bytes());
        }
    };
    let e = emf(&pict(50, 50, |v| {
        poly(v, 0x0071);
        poly(v, 0x0070);
    }));
    let k = kinds(&e);
    assert!(k.contains(&86) && k.contains(&87), "POLYGON16 and POLYLINE16: {k:?}");
    let pg = record(&e, 86);
    assert_eq!(i32_at(pg, 24), 3);
    let p = deckcraft_metafile::parse(&e).unwrap();
    let ps = paths(&p);
    assert_eq!(ps[0].0, Some(BLACK));
    assert!(close(ps[0].2, [0.0, 0.0, 40.0, 40.0]), "{:?}", ps[0].2);
    assert!(ps[1].1.is_some() && ps[1].0.is_none());
}

fn long_text(v: &mut Vec<u8>, y: i16, x: i16, text: &[u8]) {
    op(v, 0x0028, &[]);
    be16(v, y as u16);
    be16(v, x as u16);
    v.push(text.len() as u8);
    v.extend_from_slice(text);
}

#[test]
fn text_runs_with_font_size_face_and_offsets() {
    let p = parsed(&pict(200, 100, |v| {
        op(v, 0x0003, &[0, 20]); // Times
        op(v, 0x000D, &[0, 18]);
        op(v, 0x0004, &[1]); // bold
        rgb(v, 0x001A, 0, 0, 0xFFFF);
        long_text(v, 30, 10, b"Caf\x8E");
        op(v, 0x0004, &[2]); // italic
        op(v, 0x0029, &[40, 2]);
        v.extend_from_slice(b"ab");
        op(v, 0x002A, &[20, 1]);
        v.push(b'c');
        op(v, 0x002B, &[5, 5, 1]);
        v.push(b'd');
    }));
    let t = texts(&p);
    assert_eq!(t.len(), 4);
    assert_eq!(t[0].text, "Café", "Mac Roman 0x8E is e-acute");
    assert_eq!(t[0].font.family, "Times");
    assert_eq!(t[0].font.weight, 700);
    assert!((t[0].font.height.abs() - 18.0).abs() < 0.01, "{}", t[0].font.height);
    assert_eq!(t[0].color, BLUE);
    assert_eq!(t[0].v_align, VAlign::Baseline);
    assert!(t[1].font.italic && t[1].font.weight == 400);
    let origin = |t: &deckcraft_metafile::Text| (t.transform[4].round() as i32, t.transform[5].round() as i32);
    assert_eq!(origin(t[0]), (10, 30));
    assert_eq!(origin(t[1]), (50, 30), "DHText moves right of the last text");
    assert_eq!(origin(t[2]), (50, 50), "DVText moves down");
    assert_eq!(origin(t[3]), (55, 55), "DHDVText moves both");
}

#[test]
fn font_name_opcode_names_the_font_and_ratio_scales_it() {
    let p = parsed(&pict(200, 100, |v| {
        let name = b"Arial";
        op(v, 0x002C, &[]);
        be16(v, 3 + name.len() as u16);
        be16(v, 1234);
        v.push(name.len() as u8);
        v.extend_from_slice(name);
        op(v, 0x0003, &[0x04, 0xD2]);
        op(v, 0x000D, &[0, 10]);
        op(v, 0x0010, &[0, 2, 0, 1, 0, 1, 0, 1]); // ratio v 2 / 1
        long_text(v, 30, 10, b"x");
        op(v, 0x0003, &[0, 23]);
        long_text(v, 60, 10, b"a");
    }));
    let t = texts(&p);
    assert_eq!(t[0].font.family, "Arial");
    assert!((t[0].font.height.abs() - 20.0).abs() < 0.01);
    assert_eq!(t[1].font.family, "Symbol");
    assert_eq!(t[1].font.charset, 2);
}

#[test]
fn mac_roman_upper_half() {
    for (b, c) in [(0x80u8, 'Ä'), (0x8E, 'é'), (0xA5, '•'), (0xC9, '…'), (0xD2, '“'), (0xDB, '€'), (0xF0, '\u{F8FF}'), (0xFF, 'ˇ'), (b'A', 'A')]
    {
        assert_eq!(super::mac_roman(b), c, "{b:#x}");
    }
}

#[test]
fn clip_rect_clips_and_frame_clip_is_dropped() {
    let e = emf(&pict(100, 100, |v| {
        op(v, 0x0001, &[0, 10]);
        rect(v, 0, 0, 100, 100);
        op(v, 0x0031, &[]);
        rect(v, 0, 0, 10, 10);
        op(v, 0x0001, &[0, 10]);
        rect(v, 20, 20, 40, 40);
        op(v, 0x0031, &[]);
        rect(v, 0, 0, 100, 100);
        op(v, 0x0001, &[0, 10]);
        rect(v, -5, -5, 200, 200);
        op(v, 0x0031, &[]);
        rect(v, 50, 50, 60, 60);
    }));
    let k = kinds(&e);
    assert_eq!(k.iter().filter(|&&k| k == 30).count(), 1, "one INTERSECTCLIPRECT");
    assert_eq!(k.iter().filter(|&&k| k == 33).count(), 1, "SAVEDC");
    assert_eq!(k.iter().filter(|&&k| k == 34).count(), 1, "RESTOREDC");
    let p = deckcraft_metafile::parse(&e).unwrap();
    let regions: Vec<_> = p
        .items
        .iter()
        .map(|i| match i {
            Item::Path { region, .. } => region.clone(),
            _ => None,
        })
        .collect();
    assert_eq!(regions.len(), 3);
    assert!(regions[0].is_none() && regions[2].is_none());
    assert!(regions[1].as_ref().is_some_and(|r| close(r[0], [20.0, 20.0, 40.0, 40.0])), "{:?}", regions[1]);
}

#[test]
fn bitmap_beside_vector_lands_on_its_destination() {
    let e = emf(&pict(100, 50, |v| {
        op(v, 0x0031, &[]);
        rect(v, 0, 0, 5, 5);
        // A 2x2 32-bit DirectBitsRect at (v10, h20): red, green / blue, white.
        op(v, 0x009A, &[0, 0, 0, 0xFF]);
        be16(v, 8 | 0x8000);
        rect(v, 0, 0, 2, 2);
        v.extend_from_slice(&[0, 0, 0, 1, 0, 0, 0, 0, 0, 0x48, 0, 0, 0, 0x48, 0, 0, 0, 16, 0, 32, 0, 3, 0, 8]);
        v.extend_from_slice(&[0; 12]);
        rect(v, 0, 0, 2, 2);
        rect(v, 10, 20, 14, 24);
        be16(v, 0);
        v.extend_from_slice(&[0, 255, 0, 0, 0, 0, 255, 0, 0, 0, 0, 255, 0, 255, 255, 255]);
    }));
    let p = deckcraft_metafile::parse(&e).unwrap();
    let bmp = p.items.iter().find_map(|i| match i {
        Item::Bitmap { rect, width, height, rgba, .. } => Some((*rect, *width, *height, rgba.clone())),
        _ => None,
    });
    let (rect, w, h, rgba) = bmp.expect("a bitmap");
    assert!(close(rect, [20.0, 10.0, 4.0, 4.0]), "{rect:?}");
    assert_eq!((w, h), (2, 2));
    assert_eq!(&rgba[..4], &RED);
    assert_eq!(&rgba[8..12], &BLUE);
}

#[test]
fn unknown_opcode_keeps_what_was_drawn() {
    let e = emf(&pict(50, 50, |v| {
        op(v, 0x0031, &[]);
        rect(v, 0, 0, 5, 5);
        op(v, 0x00FE, &[0, 0, 0, 0]); // reserved, zero-length
        op(v, 0x0031, &[]);
        rect(v, 10, 10, 15, 15);
    }));
    assert_eq!(kinds(&e).iter().filter(|&&k| k == 43).count(), 2);
    let mut v = pict(50, 50, |v| {
        op(v, 0x0031, &[]);
        rect(v, 0, 0, 5, 5);
    });
    v.truncate(v.len() - 2);
    v.extend_from_slice(&[0x00, 0x24]); // reserved with a length that runs past the end
    let e = emf(&v);
    assert_eq!(kinds(&e).iter().filter(|&&k| k == 43).count(), 1);
    assert_eq!(*kinds(&e).last().unwrap(), 14);
}

#[test]
fn invert_only_picture_draws_nothing() {
    assert!(
        to_picture(&pict(50, 50, |v| {
            op(v, 0x0033, &[]);
            rect(v, 0, 0, 5, 5);
        }))
        .is_none()
    );
}

#[test]
fn hostile_vector_input_never_panics() {
    let mut seed = 0x9E37_79B9u32;
    let ops = [0x0001u16, 0x0007, 0x0009, 0x000D, 0x001A, 0x0020, 0x0022, 0x0028, 0x002B, 0x002C, 0x0031, 0x0060, 0x0071, 0x009A];
    for _ in 0..3000 {
        let bytes = pict(64, 64, |v| {
            op(v, 0x0031, &[]);
            rect(v, 0, 0, 5, 5);
            for _ in 0..6 {
                seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
                op(v, ops[(seed >> 16) as usize % ops.len()], &[]);
                for _ in 0..(seed >> 8) % 24 {
                    seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
                    v.push((seed >> 16) as u8);
                }
            }
        });
        if let Some(p) = to_picture(&bytes)
            && p.ext == "emf"
        {
            deckcraft_metafile::parse(&p.data).expect("a readable EMF");
        }
    }
}

/// A vector PICT stored in a 0xF01C blip (instance 0x543, two UIDs) decodes to the EMF.
#[test]
fn vector_pict_blip_decodes_to_emf() {
    let pict = pict(40, 20, |v| {
        op(v, 0x0031, &[]);
        rect(v, 0, 0, 10, 10);
    });
    let mut data = vec![0u8; 32];
    let mut mh = vec![0u8; 34];
    mh[0..4].copy_from_slice(&u32::try_from(pict.len()).unwrap().to_le_bytes());
    mh[28..32].copy_from_slice(&u32::try_from(pict.len()).unwrap().to_le_bytes());
    mh[32] = 0xFE;
    mh[33] = 0xFE;
    data.extend_from_slice(&mh);
    data.extend_from_slice(&pict);
    let rec = Rec { ver: 0, instance: 0x543, kind: 0xF01C, data: &data, offset: 0 };
    let p = crate::blip::decode(&rec, usize::MAX).expect("PICT blip decodes");
    assert_eq!((p.ext, p.content_type), ("emf", "image/x-emf"));
    assert!(deckcraft_metafile::parse(&p.data).is_ok());
}

#[path = "tests_pict_pen_pixpat.rs"]
mod pen_pixpat;
