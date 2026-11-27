//! Pattern reveals of the Blinds, Checkerboard, Random Bars and Wheel effects (ECMA-376 Part 1
//! §19.5.3 `p:animEffect` filters `blinds`, `checkerboard`, `randombar` and `wheel`).
//!
//! The pattern lives in shape-local unit space (`u` to the right, `v` down, both 0..1). `f` is the
//! share of the reveal done: 0 shows nothing, 1 the whole shape. Exit forms play the entrance
//! backwards, so they need no flag of their own.

use serde::{Deserialize, Serialize};

/// Slats of Blinds.
pub const BLINDS_SLATS: u32 = 6;
/// Cells along each side of the Checkerboard grid.
pub const CHECKER_CELLS: u32 = 8;
/// Thin lines Random Bars cuts the shape into (a power of two: the shuffle below relies on it).
pub const RANDOM_BAR_LINES: u32 = 128;
/// Points per degree of a Wheel wedge's arc.
const WHEEL_POINTS_PER_DEGREE: f64 = 2.0;
/// Most Wheel spokes; more are drawn as this many.
const MAX_SPOKES: u32 = 64;

/// The pattern a shape is revealed through, at full opacity.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Reveal {
    /// Equal bands (horizontal unless `vertical`), each shown from its top (left) edge.
    Blinds { vertical: bool, f: f64 },
    /// A grid of cells, odd rows (columns when `down`) shifted half a cell, each filled from its
    /// left (top) edge.
    Checker { down: bool, f: f64 },
    /// Thin lines (horizontal unless `vertical`) switched on in a fixed shuffled order.
    RandomBars { vertical: bool, f: f64 },
    /// `spokes` equal sectors from 12 o'clock, each swept clockwise.
    Wheel { spokes: u32, f: f64 },
}

impl Reveal {
    /// Share of the reveal done.
    pub fn progress(&self) -> f64 {
        match *self {
            Reveal::Blinds { f, .. } | Reveal::Checker { f, .. } | Reveal::RandomBars { f, .. } | Reveal::Wheel { f, .. } => f,
        }
    }

    fn with_progress(self, g: f64) -> Reveal {
        match self {
            Reveal::Blinds { vertical, .. } => Reveal::Blinds { vertical, f: g },
            Reveal::Checker { down, .. } => Reveal::Checker { down, f: g },
            Reveal::RandomBars { vertical, .. } => Reveal::RandomBars { vertical, f: g },
            Reveal::Wheel { spokes, .. } => Reveal::Wheel { spokes: spokes.clamp(1, MAX_SPOKES), f: g },
        }
    }

    /// Progress clamped to 0..1 (non-finite: fully shown) and spokes to a sane count.
    pub fn sanitized(self) -> Reveal {
        let f = self.progress();
        let g = if f.is_finite() { f.clamp(0.0, 1.0) } else { 1.0 };
        self.with_progress(g)
    }

    /// Whether shape-local point (`u`, `v`) is shown.
    pub fn contains(&self, u: f64, v: f64) -> bool {
        let r = self.sanitized();
        let f = r.progress();
        if f >= 1.0 {
            return true;
        }
        if f <= 0.0 || !u.is_finite() || !v.is_finite() {
            return false;
        }
        match r {
            Reveal::Blinds { vertical, .. } => {
                let a = if vertical { u } else { v };
                let n = f64::from(BLINDS_SLATS);
                let k = (a * n).floor();
                a * n - k < f
            }
            Reveal::Checker { down, .. } => {
                let (along, across) = if down { (v, u) } else { (u, v) };
                let n = f64::from(CHECKER_CELLS);
                let row = (across * n).floor();
                let shift = if row.rem_euclid(2.0) >= 1.0 { 0.5 } else { 0.0 };
                let x = along * n + shift;
                x - x.floor() < f
            }
            Reveal::RandomBars { vertical, .. } => {
                let a = if vertical { u } else { v };
                let n = RANDOM_BAR_LINES;
                let line = (a * f64::from(n)).floor().clamp(0.0, f64::from(n - 1)) as u32;
                f64::from(bar_rank(line)) < f * f64::from(n)
            }
            Reveal::Wheel { spokes, .. } => {
                let sector = 360.0 / f64::from(spokes);
                let (dx, dy) = (u - 0.5, v - 0.5);
                if dx == 0.0 && dy == 0.0 {
                    return true;
                }
                // Clockwise from 12 o'clock (v points down).
                let angle = dx.atan2(-dy).to_degrees().rem_euclid(360.0);
                angle.rem_euclid(sector) < f * sector
            }
        }
    }

    /// The shown area as polygons in unit space (each a closed outline; they don't overlap). Empty
    /// when nothing is shown. Parts may reach past the unit square; callers clip to the shape.
    pub fn polygons(&self) -> Vec<Vec<(f64, f64)>> {
        let r = self.sanitized();
        let f = r.progress();
        if f <= 0.0 {
            return vec![];
        }
        if f >= 1.0 {
            return vec![rect(false, 0.0, 1.0, 0.0, 1.0)];
        }
        match r {
            Reveal::Blinds { vertical, .. } => {
                let n = f64::from(BLINDS_SLATS);
                (0..BLINDS_SLATS)
                    .map(|k| {
                        let a = f64::from(k) / n;
                        rect(!vertical, a, a + f / n, 0.0, 1.0)
                    })
                    .collect()
            }
            Reveal::Checker { down, .. } => {
                let n = f64::from(CHECKER_CELLS);
                let mut out = vec![];
                for row in 0..CHECKER_CELLS {
                    let shift = if row % 2 == 1 { 0.5 } else { 0.0 };
                    let (t, b) = (f64::from(row) / n, f64::from(row + 1) / n);
                    for c in 0..=CHECKER_CELLS {
                        let l = (f64::from(c) - shift) / n;
                        let (l, r) = (l.max(0.0), (l + f / n).min(1.0));
                        if r > l {
                            out.push(rect(down, l, r, t, b));
                        }
                    }
                }
                out
            }
            Reveal::RandomBars { vertical, .. } => {
                let n = RANDOM_BAR_LINES;
                let shown = |i: u32| f64::from(bar_rank(i)) < f * f64::from(n);
                let mut out = vec![];
                let mut start: Option<u32> = None;
                for i in 0..=n {
                    match (start, i < n && shown(i)) {
                        (None, true) => start = Some(i),
                        (Some(s), false) => {
                            out.push(rect(vertical, 0.0, 1.0, f64::from(s) / f64::from(n), f64::from(i) / f64::from(n)));
                            start = None;
                        }
                        _ => {}
                    }
                }
                out
            }
            Reveal::Wheel { spokes, .. } => {
                let sector = 360.0 / f64::from(spokes);
                let sweep = f * sector;
                let steps = ((sweep * WHEEL_POINTS_PER_DEGREE).ceil() as usize).max(1);
                // Far enough out to cover the corners of the unit square.
                let radius = 1.0;
                (0..spokes)
                    .map(|k| {
                        let a0 = f64::from(k) * sector;
                        let mut pts = Vec::with_capacity(steps + 2);
                        pts.push((0.5, 0.5));
                        for i in 0..=steps {
                            let a = (a0 + sweep * i as f64 / steps as f64).to_radians();
                            pts.push((0.5 + radius * a.sin(), 0.5 - radius * a.cos()));
                        }
                        pts
                    })
                    .collect()
            }
        }
    }
}

/// A rectangle spanning `a0..a1` along the pattern's axis and `b0..b1` across it; with `swap`
/// the first range is `v` instead of `u`.
fn rect(swap: bool, a0: f64, a1: f64, b0: f64, b1: f64) -> Vec<(f64, f64)> {
    let p = |a: f64, b: f64| if swap { (b, a) } else { (a, b) };
    vec![p(a0, b0), p(a1, b0), p(a1, b1), p(a0, b1)]
}

/// The turn (0..RANDOM_BAR_LINES) at which Random Bars switches line `i` on: a fixed shuffle,
/// built from steps that are each one-to-one on 7-bit numbers, so every line has its own turn.
fn bar_rank(i: u32) -> u32 {
    let mask = RANDOM_BAR_LINES - 1;
    let mut x = i & mask;
    x = x.wrapping_mul(109).wrapping_add(37) & mask;
    x ^= x >> 3;
    x = x.wrapping_mul(77).wrapping_add(11) & mask;
    x ^= x >> 4;
    x = x.wrapping_mul(53) & mask;
    x
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn random_bar_turns_are_a_shuffle() {
        let mut seen = vec![false; RANDOM_BAR_LINES as usize];
        for i in 0..RANDOM_BAR_LINES {
            seen[bar_rank(i) as usize] = true;
        }
        assert!(seen.iter().all(|s| *s));
        // Not simply in order.
        assert!((0..8).any(|i| bar_rank(i + 1) != bar_rank(i) + 1));
    }

    #[test]
    fn polygons_agree_with_contains() {
        for r in [
            Reveal::Blinds { vertical: false, f: 0.4 },
            Reveal::Blinds { vertical: true, f: 0.7 },
            Reveal::Checker { down: false, f: 0.3 },
            Reveal::Checker { down: true, f: 0.6 },
            Reveal::RandomBars { vertical: false, f: 0.5 },
            Reveal::RandomBars { vertical: true, f: 0.2 },
            Reveal::Wheel { spokes: 1, f: 0.35 },
            Reveal::Wheel { spokes: 3, f: 0.8 },
        ] {
            let polys = r.polygons();
            let n = 61;
            for i in 0..n {
                for j in 0..n {
                    let (u, v) = ((i as f64 + 0.37) / n as f64, (j as f64 + 0.61) / n as f64);
                    let inside = polys.iter().any(|p| point_in(p, u, v));
                    assert_eq!(inside, r.contains(u, v), "{r:?} at ({u}, {v})");
                }
            }
        }
    }

    fn point_in(p: &[(f64, f64)], x: f64, y: f64) -> bool {
        let mut inside = false;
        let mut j = p.len() - 1;
        for i in 0..p.len() {
            let ((xi, yi), (xj, yj)) = (p[i], p[j]);
            if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
                inside = !inside;
            }
            j = i;
        }
        inside
    }
}
