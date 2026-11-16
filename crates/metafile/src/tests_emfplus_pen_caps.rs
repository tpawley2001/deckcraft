//! EMF+ pens: dash patterns and styles (MS-EMFPLUS 2.2.2.33, 2.1.1.18, 2.2.2.16), line caps and custom
//! line caps (2.1.1.18 LineCapType, 2.2.1.2, 2.2.2.12), and placeable-WMF images whose placeable header
//! is padded to 24 bytes (2.2.2.27), as GDI+ writes them.

use crate::{Item, Seg, parse};

fn h32(v: u32) -> Vec<u8> {
    v.to_le_bytes().to_vec()
}

fn f32s(v: &[f32]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}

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

fn emf(records: &[Vec<u8>]) -> Vec<u8> {
    let body: Vec<u8> = records.concat();
    let eof = erec(14, &[0; 12]);
    let total = 88 + body.len() + eof.len();
    let mut h = vec![0u8; 88];
    h[0..4].copy_from_slice(&1u32.to_le_bytes());
    h[4..8].copy_from_slice(&88u32.to_le_bytes());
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

fn prec(typ: u16, flags: u16, data: &[u8]) -> Vec<u8> {
    let mut d = data.to_vec();
    while !d.len().is_multiple_of(4) {
        d.push(0);
    }
    let mut v = typ.to_le_bytes().to_vec();
    v.extend(flags.to_le_bytes());
    v.extend(((12 + d.len()) as u32).to_le_bytes());
    v.extend((d.len() as u32).to_le_bytes());
    v.extend(d);
    v
}

fn plus_comment(recs: &[Vec<u8>]) -> Vec<u8> {
    let body = recs.concat();
    let mut p = ((body.len() + 4) as u32).to_le_bytes().to_vec();
    p.extend(0x2B46_4D45u32.to_le_bytes());
    p.extend(body);
    erec(70, &p)
}

const VERSION: u32 = 0xDBC0_1002;
const RED: [u8; 4] = [255, 0, 0, 255];

/// An EMF+-only file holding the given EMF+ records.
fn plus_file(recs: &[Vec<u8>]) -> Vec<u8> {
    let mut all = vec![prec(0x4001, 0, &[h32(VERSION), h32(0), h32(96), h32(96)].concat())];
    all.extend_from_slice(recs);
    all.push(prec(0x4002, 0, &[]));
    emf(&[plus_comment(&all)])
}

/// EmfPlusObject record: kind << 8 | id.
fn object(kind: u16, id: u16, data: &[u8]) -> Vec<u8> {
    prec(0x4008, (kind << 8) | id, data)
}

/// Pen object (world units) with the given PenDataFlags, optional data and a solid red brush.
fn pen(flags: u32, width: f32, optional: &[u8]) -> Vec<u8> {
    let mut d = [h32(VERSION), h32(0), h32(flags), h32(0), f32s(&[width])].concat();
    d.extend_from_slice(optional);
    d.extend([h32(VERSION), h32(0), h32(0xFFFF_0000)].concat());
    object(2, 0, &d)
}

/// Path object: an open polyline through `pts`.
fn polyline(id: u16, pts: &[(f32, f32)]) -> Vec<u8> {
    let mut d = [h32(VERSION), h32(pts.len() as u32), h32(0)].concat();
    for &(x, y) in pts {
        d.extend(f32s(&[x, y]));
    }
    d.push(0);
    d.extend(std::iter::repeat_n(1u8, pts.len() - 1));
    object(3, id, &d)
}

/// EmfPlusDrawPath: path object `path`, pen object 0.
fn draw_path(path: u16) -> Vec<u8> {
    prec(0x4015, path, &h32(0))
}

/// Stroked path items in output order.
fn strokes(items: &[Item]) -> Vec<&Vec<Seg>> {
    items
        .iter()
        .filter_map(|i| match i {
            Item::Path { segs, stroke: Some(_), fill: None, .. } => Some(segs),
            _ => None,
        })
        .collect()
}

/// Filled (unstroked) path items.
fn fills(items: &[Item]) -> Vec<(&Vec<Seg>, [u8; 4])> {
    items
        .iter()
        .filter_map(|i| match i {
            Item::Path { segs, fill: Some(f), .. } => Some((segs, *f)),
            _ => None,
        })
        .collect()
}

/// (start x, end x) of each subpath of a horizontal stroke.
fn runs(segs: &[Seg]) -> Vec<(f32, f32)> {
    let mut out: Vec<(f32, f32)> = Vec::new();
    for s in segs {
        match *s {
            Seg::Move(x, _) => out.push((x, x)),
            Seg::Line(x, _) | Seg::Cubic(_, _, _, _, x, _) => {
                if let Some(last) = out.last_mut() {
                    last.1 = x;
                }
            }
            Seg::Close => {}
        }
    }
    out
}

fn bbox(segs: &[Seg]) -> [f32; 4] {
    let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    let mut add = |x: f32, y: f32| {
        b[0] = b[0].min(x);
        b[1] = b[1].min(y);
        b[2] = b[2].max(x);
        b[3] = b[3].max(y);
    };
    for s in segs {
        match *s {
            Seg::Move(x, y) | Seg::Line(x, y) => add(x, y),
            Seg::Cubic(a, b2, c, d, e, f) => {
                add(a, b2);
                add(c, d);
                add(e, f);
            }
            Seg::Close => {}
        }
    }
    b
}

fn close(a: f32, b: f32, tol: f32) -> bool {
    (a - b).abs() <= tol
}

/// Checks a horizontal dashed stroke: `n` dashes, dash : period = `dash` : `period`.
fn assert_dashes(segs: &[Seg], n: usize, dash: f32, period: f32) {
    let r = runs(segs);
    assert_eq!(r.len(), n, "dash count; runs {r:?}");
    let p0 = r[1].0 - r[0].0;
    assert!(p0 > 0.0, "{r:?}");
    for w in r.windows(2) {
        assert!(close(w[1].0 - w[0].0, p0, p0 * 0.01), "uneven period {r:?}");
    }
    let d0 = r[0].1 - r[0].0;
    assert!(close(d0 / p0, dash / period, 0.01), "dash/period {} want {}; runs {r:?}", d0 / p0, dash / period);
}

#[test]
fn custom_dash_array_is_in_pen_widths() {
    // Width 2, PenDataDashedLine [4, 3] -> dashes 8 long every 14: 0..140 holds 10 dashes.
    let p = parse(&plus_file(&[pen(0x100, 2.0, &[h32(2), f32s(&[4.0, 3.0])].concat()), polyline(1, &[(0.0, 10.0), (140.0, 10.0)]), draw_path(1)]))
        .unwrap();
    let s = strokes(&p.items);
    assert_eq!(s.len(), 1, "{:?}", p.items);
    assert_dashes(s[0], 10, 8.0, 14.0);
}

#[test]
fn dash_line_style_without_an_array_uses_three_one() {
    // LineStyle Dash (1) = [3, 1] widths; width 2 -> 6 on, 2 off, period 8: 0..80 holds 10 dashes.
    let p = parse(&plus_file(&[pen(0x20, 2.0, &h32(1)), polyline(1, &[(0.0, 10.0), (80.0, 10.0)]), draw_path(1)])).unwrap();
    let s = strokes(&p.items);
    assert_eq!(s.len(), 1, "{:?}", p.items);
    assert_dashes(s[0], 10, 6.0, 8.0);
}

#[test]
fn solid_pen_stays_one_run() {
    let p = parse(&plus_file(&[pen(0, 2.0, &[]), polyline(1, &[(0.0, 10.0), (80.0, 10.0)]), draw_path(1)])).unwrap();
    let s = strokes(&p.items);
    assert_eq!(s.len(), 1, "{:?}", p.items);
    assert_eq!(runs(s[0]).len(), 1);
}

/// EmfPlusCustomLineCap, type Default, fill path = triangle (3,-6) (0,0) (-3,-6), base inset 5 widths
/// (the arrowhead real Visio diagrams store).
fn triangle_cap() -> Vec<u8> {
    let mut path = [h32(VERSION), h32(3), h32(0)].concat();
    path.extend(f32s(&[3.0, -6.0, 0.0, 0.0, -3.0, -6.0]));
    path.extend([0u8, 1, 0x81]);
    path.push(0);
    let mut cap = [h32(VERSION), h32(0)].concat();
    cap.extend(h32(1)); // CustomLineCapDataFillPath
    cap.extend(h32(2)); // BaseCap
    cap.extend(f32s(&[5.0])); // BaseInset
    cap.extend([h32(0), h32(0), h32(0)].concat()); // stroke start cap, end cap, join
    cap.extend(f32s(&[10.0, 1.0, 0.0, 0.0, 0.0, 0.0])); // miter, width scale, fill/line hot spots
    cap.extend(h32(path.len() as u32));
    cap.extend(path);
    let mut d = h32(cap.len() as u32);
    d.extend(cap);
    d
}

#[test]
fn custom_end_cap_draws_its_filled_triangle_at_the_end() {
    // Width 2: the tip sits on the end point (100), 12 long and 12 across; the line stops 10 short (inset).
    let p =
        parse(&plus_file(&[pen(0x4 | 0x1000, 2.0, &[h32(0xFF), triangle_cap()].concat()), polyline(1, &[(0.0, 50.0), (100.0, 50.0)]), draw_path(1)]))
            .unwrap();
    let s = strokes(&p.items);
    assert_eq!(s.len(), 1, "{:?}", p.items);
    let r = runs(s[0]);
    assert_eq!(r.len(), 1, "{r:?}");
    let (x0, x1) = r[0];
    let scale = (x1 - x0) / 90.0;
    let f = fills(&p.items);
    assert_eq!(f.len(), 1, "one cap fill: {:?}", p.items);
    assert_eq!(f[0].1, RED);
    let b = bbox(f[0].0);
    assert!(close(b[2], x0 + 100.0 * scale, 0.02 * scale * 100.0), "tip at the end point: {b:?} x0 {x0} scale {scale}");
    assert!(close(b[2] - b[0], 12.0 * scale, 0.5 * scale), "6 widths long: {b:?}");
    assert!(close(b[3] - b[1], 12.0 * scale, 0.5 * scale), "6 widths across: {b:?}");
}

#[test]
fn arrow_anchor_end_cap_draws_a_filled_head() {
    let p = parse(&plus_file(&[pen(0x4, 2.0, &h32(0x14)), polyline(1, &[(0.0, 50.0), (100.0, 50.0)]), draw_path(1)])).unwrap();
    let s = strokes(&p.items);
    assert_eq!(s.len(), 1, "{:?}", p.items);
    let line = bbox(s[0]);
    let f = fills(&p.items);
    assert_eq!(f.len(), 1, "one anchor fill: {:?}", p.items);
    assert_eq!(f[0].1, RED);
    let b = bbox(f[0].0);
    let tol = (line[2] - line[0]) * 0.03;
    assert!(b[2] >= line[2] - tol && b[0] < line[2], "head at the end point: head {b:?} line {line:?}");
}

/// A placeable WMF (100 x 100 logical units at 1440/inch) that fills a red rectangle; `pad` inserts the
/// 2 zero bytes GDI+ writes between the placeable header and the META header.
fn red_wmf(pad: bool) -> Vec<u8> {
    let words = |v: &[u16]| v.iter().flat_map(|w| w.to_le_bytes()).collect::<Vec<u8>>();
    let mut head = words(&[0xCDD7, 0x9AC6, 0, 0, 0, 100, 100, 1440, 0, 0]);
    let sum = (0..10).fold(0u16, |a, i| a ^ u16::from_le_bytes([head[2 * i], head[2 * i + 1]]));
    head.extend(words(&[sum]));
    if pad {
        head.extend([0, 0]);
    }
    let mut recs = Vec::new();
    // META_CREATEBRUSHINDIRECT: BS_SOLID, COLORREF red, hatch 0.
    recs.extend([h32(7), words(&[0x02FC, 0]), h32(0x0000_00FF), words(&[0])].concat());
    recs.extend([h32(4), words(&[0x012D, 0])].concat()); // META_SELECTOBJECT 0
    recs.extend([h32(7), words(&[0x041B, 100, 100, 0, 0])].concat()); // META_RECTANGLE
    recs.extend([h32(3), words(&[0])].concat()); // META_EOF
    let size_words = (18 + recs.len()) / 2;
    let mut meta = words(&[1, 9, 0x300]);
    meta.extend(h32(size_words as u32));
    meta.extend(words(&[1]));
    meta.extend(h32(7));
    meta.extend(words(&[0]));
    [head, meta, recs].concat()
}

fn draw_wmf_image(wmf: &[u8]) -> Vec<u8> {
    let mut img = [h32(VERSION), h32(2), h32(2), h32(wmf.len() as u32)].concat();
    img.extend_from_slice(wmf);
    plus_file(&[object(5, 0, &img), prec(0x401A, 0, &[h32(0xFFFF_FFFF), h32(2), f32s(&[0.0, 0.0, 100.0, 100.0, 0.0, 0.0, 50.0, 50.0])].concat())])
}

fn has_red_fill(items: &[Item]) -> bool {
    fills(items).iter().any(|(_, c)| *c == RED)
}

#[test]
fn padded_placeable_wmf_image_draws() {
    let p = parse(&draw_wmf_image(&red_wmf(true))).unwrap();
    assert!(has_red_fill(&p.items), "{:?}", p.items);
}

#[test]
fn unpadded_placeable_wmf_image_still_draws() {
    let p = parse(&draw_wmf_image(&red_wmf(false))).unwrap();
    assert!(has_red_fill(&p.items), "{:?}", p.items);
}
