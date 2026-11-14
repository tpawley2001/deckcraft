//! The Wingdings 0xD8 bullet's 3-D arrowhead: its lower half is filled and its upper half drawn
//! hollow, only its two outer edges stroked, as in PowerPoint's PDF export.
#![allow(clippy::unwrap_used)]

use super::{Deco, DecoLine, Point, Rect, Rgba};

fn deco(stroke: f64) -> Deco {
    Deco {
        rect: Rect::new(10.0, 20.0, 27.4, 40.0),
        color: Rgba { r: 0, g: 0, b: 0, a: 255 },
        behind: false,
        para: 0,
        line: DecoLine::ArrowHead3d { notch: 5.7, stroke },
        shadow: None,
    }
}

fn twice_area(p: &[Point]) -> f64 {
    p.iter().zip(p.iter().cycle().skip(1)).map(|(a, b)| a.x * b.y - b.x * a.y).sum()
}

#[test]
fn lower_half_filled_upper_half_two_strips() {
    let d = deco(0.7);
    let polys = d.arrowhead().unwrap();
    assert_eq!(polys.len(), 3, "{polys:?}");
    // Lower half: bottom left, tip, notch.
    assert_eq!(polys[0].len(), 3);
    assert!(polys[0].contains(&Point::new(10.0, 40.0)) && polys[0].contains(&Point::new(27.4, 30.0)) && polys[0].contains(&Point::new(15.7, 30.0)));
    // Every polygon wound the same way (so a non-zero fill keeps them all); the strips lie in the
    // upper half of the ink box.
    let sign = twice_area(&polys[0]).signum();
    for p in &polys {
        assert_eq!(twice_area(p).signum(), sign, "{p:?}");
    }
    for p in &polys[1..] {
        assert!(p.iter().all(|q| q.x >= 10.0 - 1e-9 && q.x <= 27.4 + 1e-9 && q.y >= 20.0 - 1e-9 && q.y <= 30.0 + 1e-9), "{p:?}");
    }
    // The strips are thin: together much less than the upper half's area.
    let upper = twice_area(&[Point::new(10.0, 20.0), Point::new(27.4, 30.0), Point::new(15.7, 30.0)]).abs();
    let strips: f64 = polys[1..].iter().map(|p| twice_area(p).abs()).sum();
    assert!(strips > 0.0 && strips < 0.6 * upper, "strips {strips} of {upper}");
}

#[test]
fn stroke_too_thick_fills_the_upper_half() {
    let polys = deco(50.0).arrowhead().unwrap();
    assert_eq!(polys.len(), 2, "{polys:?}");
}

#[test]
fn other_lines_have_no_arrowhead() {
    let mut d = deco(0.7);
    d.line = DecoLine::Pentagon { body: 3.0 };
    assert!(d.arrowhead().is_none());
}
