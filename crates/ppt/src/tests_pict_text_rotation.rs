//! PICT picture comments TextBegin (150) / TextCenter (154) / TextEnd (151) rotate the text
//! opcodes between them (Apple Technical Note QD 091).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use deckcraft_metafile::Item;

use crate::pict::to_picture;

fn be16(v: &mut Vec<u8>, x: u16) {
    v.extend_from_slice(&x.to_be_bytes());
}

fn op(v: &mut Vec<u8>, code: u16, data: &[u8]) {
    if v.len() % 2 == 1 {
        v.push(0);
    }
    be16(v, code);
    v.extend_from_slice(data);
}

/// A version 2 PICT, 200 x 200 pixels, with `body` opcodes.
fn pict(body: impl FnOnce(&mut Vec<u8>)) -> Vec<u8> {
    let mut v = vec![];
    be16(&mut v, 0);
    for x in [0i16, 0, 200, 200] {
        v.extend_from_slice(&x.to_be_bytes());
    }
    be16(&mut v, 0x0011);
    be16(&mut v, 0x02FF);
    be16(&mut v, 0x0C00);
    v.extend_from_slice(&[0; 24]);
    op(&mut v, 0x000D, &12u16.to_be_bytes()); // TxSize 12
    body(&mut v);
    op(&mut v, 0x00FF, &[]);
    v
}

fn long_text(v: &mut Vec<u8>, y: i16, x: i16, s: &str) {
    let mut d = vec![];
    d.extend_from_slice(&y.to_be_bytes());
    d.extend_from_slice(&x.to_be_bytes());
    d.push(s.len() as u8);
    d.extend_from_slice(s.as_bytes());
    op(v, 0x0028, &d);
}

fn text_begin(v: &mut Vec<u8>, angle_cw: i16) {
    op(v, 0x00A0, &191u16.to_be_bytes());
    let mut d = vec![];
    d.extend_from_slice(&150u16.to_be_bytes());
    d.extend_from_slice(&6u16.to_be_bytes());
    d.extend_from_slice(&[0, 0]);
    d.extend_from_slice(&angle_cw.to_be_bytes());
    d.extend_from_slice(&[1, 0]);
    op(v, 0x00A1, &d);
    let mut c = vec![];
    c.extend_from_slice(&154u16.to_be_bytes());
    c.extend_from_slice(&8u16.to_be_bytes());
    c.extend_from_slice(&[0; 8]);
    op(v, 0x00A1, &c);
}

fn text_end(v: &mut Vec<u8>) {
    op(v, 0x00A0, &151u16.to_be_bytes());
}

/// (text, direction of the text's +x axis on the page) for every text item.
fn dirs(p: &[u8]) -> Vec<(String, (f64, f64))> {
    let pic = to_picture(p).expect("a picture");
    let mf = deckcraft_metafile::parse(&pic.data).expect("emf parses");
    mf.items
        .iter()
        .filter_map(|i| match i {
            Item::Text(t) => {
                let [a, b, ..] = t.transform;
                let n = (a * a + b * b).sqrt().max(1e-9);
                Some((t.text.clone(), (a / n, b / n)))
            }
            _ => None,
        })
        .collect()
}

fn near(d: (f64, f64), e: (f64, f64)) -> bool {
    (d.0 - e.0).abs() < 0.01 && (d.1 - e.1).abs() < 0.01
}

#[test]
fn text_begin_270_clockwise_reads_bottom_to_top() {
    let p = pict(|v| {
        text_begin(v, 270);
        long_text(v, 100, 50, "ABC");
        text_end(v);
    });
    let t = dirs(&p);
    assert_eq!(t.len(), 1, "{t:?}");
    assert_eq!(t[0].0, "ABC");
    assert!(near(t[0].1, (0.0, -1.0)), "{t:?}");
}

#[test]
fn text_begin_90_clockwise_reads_top_to_bottom() {
    let p = pict(|v| {
        text_begin(v, 90);
        long_text(v, 100, 50, "ABC");
        text_end(v);
    });
    let t = dirs(&p);
    assert_eq!(t.len(), 1, "{t:?}");
    assert!(near(t[0].1, (0.0, 1.0)), "{t:?}");
}

#[test]
fn text_without_comments_stays_horizontal() {
    let t = dirs(&pict(|v| long_text(v, 100, 50, "ABC")));
    assert_eq!(t.len(), 1, "{t:?}");
    assert!(near(t[0].1, (1.0, 0.0)), "{t:?}");
}

#[test]
fn text_end_restores_horizontal_text() {
    let p = pict(|v| {
        text_begin(v, 270);
        long_text(v, 100, 50, "ABC");
        text_end(v);
        long_text(v, 150, 50, "DEF");
    });
    let t = dirs(&p);
    assert_eq!(t.len(), 2, "{t:?}");
    assert!(near(t[0].1, (0.0, -1.0)), "{t:?}");
    assert_eq!(t[1].0, "DEF");
    assert!(near(t[1].1, (1.0, 0.0)), "{t:?}");
}

/// A TextBegin comment with raw `data` (no TextCenter).
fn text_begin_data(v: &mut Vec<u8>, data: &[u8]) {
    let mut d = vec![];
    d.extend_from_slice(&150u16.to_be_bytes());
    d.extend_from_slice(&(data.len() as u16).to_be_bytes());
    d.extend_from_slice(data);
    op(v, 0x00A1, &d);
}

#[test]
fn angle_fixed_wins_over_whole_degrees() {
    // Whole degrees say 0; the Fixed angle says 270 clockwise.
    let mut data = vec![0, 0, 0, 0, 1, 0];
    data.extend_from_slice(&(270i32 << 16).to_be_bytes());
    let p = pict(|v| {
        text_begin_data(v, &data);
        long_text(v, 100, 50, "ABC");
        text_end(v);
    });
    let t = dirs(&p);
    assert_eq!(t.len(), 1, "{t:?}");
    assert!(near(t[0].1, (0.0, -1.0)), "{t:?}");
}

#[test]
fn horizontal_flip_reverses_the_baseline() {
    let p = pict(|v| {
        text_begin_data(v, &[0, 1, 0, 0, 1, 0]);
        long_text(v, 100, 50, "ABC");
        text_end(v);
    });
    let t = dirs(&p);
    assert_eq!(t.len(), 1, "{t:?}");
    assert!(near(t[0].1, (-1.0, 0.0)), "{t:?}");
}

#[test]
fn vertical_flip_keeps_the_baseline_direction() {
    let p = pict(|v| {
        text_begin_data(v, &[0, 2, 0, 0, 1, 0]);
        long_text(v, 100, 50, "ABC");
        text_end(v);
    });
    let t = dirs(&p);
    assert_eq!(t.len(), 1, "{t:?}");
    assert!(near(t[0].1, (1.0, 0.0)), "{t:?}");
}

#[test]
fn short_and_unknown_comments_are_skipped() {
    let p = pict(|v| {
        text_begin_data(v, &[0, 0]);
        op(v, 0x00A1, &[0, 154, 0, 2, 0, 0]);
        op(v, 0x00A0, &999u16.to_be_bytes());
        long_text(v, 100, 50, "ABC");
    });
    let t = dirs(&p);
    assert_eq!(t.len(), 1, "{t:?}");
    assert!(near(t[0].1, (1.0, 0.0)), "{t:?}");
}

#[test]
fn a_long_comment_running_past_the_picture_does_not_panic() {
    let mut v = pict(|_| {});
    v.truncate(v.len() - 2);
    op(&mut v, 0x00A1, &[0, 150, 0xFF, 0xFF, 0, 0]);
    let _ = to_picture(&v);
}

/// (text, reference point) for every text item.
fn origins(p: &[u8]) -> Vec<(String, (f64, f64))> {
    let pic = to_picture(p).expect("a picture");
    let mf = deckcraft_metafile::parse(&pic.data).expect("emf parses");
    mf.items
        .iter()
        .filter_map(|i| match i {
            Item::Text(t) => Some((t.text.clone(), (t.transform[4], t.transform[5]))),
            _ => None,
        })
        .collect()
}

#[test]
fn text_center_moves_the_baseline_start() {
    // 90 clockwise about a point 10 px right of the pen: the pen (50, 100) goes to (60, 90).
    let rotated = |cx: i32| {
        pict(move |v| {
            text_begin(v, 90);
            let mut c = vec![];
            c.extend_from_slice(&154u16.to_be_bytes());
            c.extend_from_slice(&8u16.to_be_bytes());
            c.extend_from_slice(&0i32.to_be_bytes());
            c.extend_from_slice(&(cx << 16).to_be_bytes());
            op(v, 0x00A1, &c);
            long_text(v, 100, 50, "ABC");
            text_end(v);
        })
    };
    let a = origins(&rotated(0));
    let b = origins(&rotated(10));
    let (d0, d1) = (b[0].1.0 - a[0].1.0, b[0].1.1 - a[0].1.1);
    // The offset is (10, -10) in picture pixels, in whatever scale the read-back uses.
    assert!(d0 > 0.0 && (d0 + d1).abs() < 1e-6 * d0.max(1.0) + 0.01, "{a:?} {b:?}");
}

#[test]
fn rotated_text_is_drawn_through_a_clip_that_would_hide_it() {
    let p = pict(|v| {
        // Clip region: size 10, a rectangle away from the text.
        let mut c = vec![];
        c.extend_from_slice(&10u16.to_be_bytes());
        for x in [0i16, 0, 10, 10] {
            c.extend_from_slice(&x.to_be_bytes());
        }
        op(v, 0x0001, &c);
        text_begin(v, 270);
        long_text(v, 100, 50, "ABC");
        text_end(v);
        long_text(v, 150, 50, "DEF");
    });
    let pic = to_picture(&p).expect("a picture");
    let mf = deckcraft_metafile::parse(&pic.data).expect("emf parses");
    let t: Vec<_> = mf
        .items
        .iter()
        .filter_map(|i| match i {
            Item::Text(t) => Some(t),
            _ => None,
        })
        .collect();
    assert_eq!(t.len(), 2);
    assert!(t[0].clip.is_none() && t[0].region.is_none(), "{:?}", t[0].region);
    // The clip still holds for the plain text after TextEnd.
    assert!(t[1].region.is_some(), "{:?}", t[1].region);
}
