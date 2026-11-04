//! A sunburst draws siblings largest first, clockwise from 12 o'clock, and every ring in its
//! top-level branch's colour, as PowerPoint does. Measured: with branches of 258, 154 and 165
//! (file order), PowerPoint draws Branch 1 over 0-161 degrees, Branch 3 over 161-264 and Branch 2
//! over 264-360; a branch keeps its file-order colour, and its stems and leaves are not lightened.

use std::sync::Arc;

use deckcraft_model::chart::ChartType;
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};

use crate::{RenderOpts, render_slide};

/// (leaf, stem, branch, value) rows; a blank leaf ends the path at its stem.
const ROWS: [(&str, &str, &str, f64); 16] = [
    ("Leaf 1", "Stem 1", "Branch 1", 22.0),
    ("Leaf 2", "Stem 1", "Branch 1", 12.0),
    ("Leaf 3", "Stem 1", "Branch 1", 18.0),
    ("Leaf 4", "Stem 2", "Branch 1", 87.0),
    ("Leaf 5", "Stem 2", "Branch 1", 88.0),
    ("", "Leaf 6", "Branch 1", 17.0),
    ("", "Leaf 7", "Branch 1", 14.0),
    ("Leaf 8", "Stem 3", "Branch 2", 25.0),
    ("", "Leaf 9", "Branch 2", 16.0),
    ("Leaf 10", "Stem 4", "Branch 2", 24.0),
    ("Leaf 11", "Stem 4", "Branch 2", 89.0),
    ("Leaf 12", "Stem 5", "Branch 3", 16.0),
    ("Leaf 13", "Stem 5", "Branch 3", 19.0),
    ("Leaf 14", "Stem 6", "Branch 3", 86.0),
    ("Leaf 15", "Stem 6", "Branch 3", 23.0),
    ("", "Leaf 16", "Branch 3", 21.0),
];

/// The sunburst of `ROWS`, with every value of branch `scale.0` multiplied by `scale.1`.
fn deck(scale: Option<(&str, f64)>) -> Presentation {
    let mut c = Chart::sample(ChartType::Sunburst);
    c.title = None;
    c.legend = None;
    c.categories = ROWS.iter().map(|r| r.0.to_string()).collect();
    c.category_levels = vec![ROWS.iter().map(|r| r.1.to_string()).collect(), ROWS.iter().map(|r| r.2.to_string()).collect()];
    c.series.truncate(1);
    c.series[0].values = ROWS.iter().map(|r| Some(r.3 * scale.filter(|(b, _)| *b == r.2).map_or(1.0, |(_, k)| k))).collect();
    let mut p = Presentation::default();
    let sh = Shape { id: ShapeId(900), xfrm: Some(Xfrm::new(100.0, 50.0, 440.0, 440.0)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() };
    Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    p
}

fn coloured(p: [u8; 3]) -> bool {
    p.iter().map(|v| *v as u32).sum::<u32>() < 690
}

/// The coloured pixels along the ray at `deg` clockwise from 12 o'clock, from the centre of the
/// drawn circle out to its edge.
fn ray(p: &Presentation, deg: f64) -> Vec<[u8; 3]> {
    let img = render_slide(p, 0, &RenderOpts { scale: 1.0, ..Default::default() });
    let (w, h) = (img.width, img.height);
    let px = |x: u32, y: u32| {
        let q = img.pixel(x, y);
        [q[0], q[1], q[2]]
    };
    let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0, 0);
    for y in 0..h {
        for x in 0..w {
            if coloured(px(x, y)) {
                (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
            }
        }
    }
    assert!(x1 > x0 && y1 > y0, "nothing drawn");
    let (cx, cy) = ((x0 + x1) as f64 / 2.0, (y0 + y1) as f64 / 2.0);
    let r = (x1 - x0).min(y1 - y0) as f64 / 2.0;
    let a = (deg - 90.0).to_radians();
    (0..(r as i64 - 2))
        .map(|d| px((cx + d as f64 * a.cos()).round() as u32, (cy + d as f64 * a.sin()).round() as u32))
        .filter(|q| coloured(*q))
        .collect()
}

fn near(a: [u8; 3], b: [u8; 3]) -> bool {
    a.iter().zip(b).all(|(x, y)| (*x as i32 - y as i32).abs() <= 8)
}

/// The colour of `branch` alone: drawn with the other branches as thin slivers, the ray at 180
/// degrees runs through it only.
fn colour_of(branch: &str) -> [u8; 3] {
    let pts = ray(&deck(Some((branch, 1000.0))), 180.0);
    assert!(!pts.is_empty(), "{branch}: nothing on the ray");
    pts[pts.len() / 2]
}

#[test]
fn largest_branch_first_and_rings_in_the_branch_colour() {
    let p = deck(None);
    for (deg, branch) in [(70.0, "Branch 1"), (200.0, "Branch 3"), (300.0, "Branch 2")] {
        let want = colour_of(branch);
        let pts = ray(&p, deg);
        assert!(pts.len() > 20, "{deg} deg: only {} coloured pixels", pts.len());
        let good = pts.iter().filter(|q| near(**q, want)).count();
        assert!(
            good as f64 >= pts.len() as f64 * 0.85,
            "{deg} deg should be {branch} {want:?} at every depth: {good} of {} pixels match (first {:?}, last {:?})",
            pts.len(),
            pts.first(),
            pts.last()
        );
    }
}

#[test]
fn branches_keep_their_file_order_colours() {
    let (b1, b2, b3) = (colour_of("Branch 1"), colour_of("Branch 2"), colour_of("Branch 3"));
    assert!(!near(b1, b2) && !near(b1, b3) && !near(b2, b3), "{b1:?} {b2:?} {b3:?}");
}
