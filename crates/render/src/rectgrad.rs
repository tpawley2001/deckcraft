//! Rectangle path gradients (`a:path path="rect"`, ECMA-376 Part 1 §20.1.8.46) as vector paint,
//! for canvases that write vectors (PDF): the same contours `pathgrad` rasterises, drawn as up
//! to four axial gradients.
//!
//! The colour position at a point is the larger of its horizontal and vertical distances from
//! the focus rectangle F, each as a share of the room from F to that side of the box B. The lines
//! where the two shares are equal run from F's corners to B's corners, so they cut B outside F
//! into four trapezoids, one per side; inside each the position grows linearly from F's side
//! (0) to B's side (1), which is an axial gradient. Inside F the position is 0.

use deckcraft_color::Rgba;
use kurbo::{BezPath, Point, Rect, Shape as _};

use crate::canvas::{Canvas, Paint};
use crate::paint::fade;

/// Narrowest room between F and a side of B that still makes a wedge (as `pathgrad`'s divisor).
const MIN_ROOM: f64 = 1e-9;

/// Which side of the box a wedge reaches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Side {
    Top,
    Right,
    Bottom,
    Left,
}

/// One trapezoid between a side of F and the same side of B, with the axial gradient over it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Wedge {
    pub side: Side,
    /// B's two corners on this side, then F's two (the same order around).
    pub quad: [Point; 4],
    /// Position 0 (on F's side) and position 1 (on B's side).
    pub start: Point,
    pub end: Point,
}

impl Wedge {
    /// The colour position of `p` along this wedge's axis (unclamped).
    #[cfg(test)]
    pub fn position(&self, p: Point) -> f64 {
        let d = self.end - self.start;
        let len2 = d.hypot2();
        if len2 <= 0.0 { 0.0 } else { (p - self.start).dot(d) / len2 }
    }

    pub fn path(&self) -> BezPath {
        let mut b = BezPath::new();
        let [a, c, e, g] = self.quad;
        b.move_to(a);
        b.line_to(c);
        b.line_to(e);
        b.line_to(g);
        b.close_path();
        b
    }

    /// Whether `p` lies in the trapezoid (edges included).
    #[cfg(test)]
    fn contains(&self, p: Point) -> bool {
        let q = self.quad;
        let mut sign = 0.0f64;
        for i in 0..4 {
            let (a, b) = (q[i], q[(i + 1) % 4]);
            let c = (b - a).cross(p - a);
            if c.abs() <= 1e-9 {
                continue;
            }
            if sign == 0.0 {
                sign = c.signum();
            } else if c.signum() != sign {
                return false;
            }
        }
        true
    }
}

/// The focus rectangle and the wedges that have area, in the order top, right, bottom, left.
#[derive(Clone, Debug)]
pub(crate) struct Geometry {
    pub bounds: Rect,
    pub focus: Rect,
    pub wedges: Vec<Wedge>,
}

impl Geometry {
    pub fn wedge(&self, side: Side) -> Option<&Wedge> {
        self.wedges.iter().find(|w| w.side == side)
    }

    /// The colour position at `p` (0..1) as the wedges draw it.
    #[cfg(test)]
    pub fn position(&self, p: Point) -> f64 {
        let f = self.focus;
        if p.x >= f.x0 && p.x <= f.x1 && p.y >= f.y0 && p.y <= f.y1 {
            return 0.0;
        }
        self.wedges.iter().filter(|w| w.contains(p)).map(|w| w.position(p)).fold(0.0f64, f64::max).clamp(0.0, 1.0)
    }
}

/// The wedges of a `rect` path gradient over `bounds` (the box `pathgrad` lays it out in) with
/// focus insets `focus`; `None` for an empty or non-finite box.
pub(crate) fn geometry(bounds: Rect, focus: [f64; 4]) -> Option<Geometry> {
    if !bounds.is_finite() || bounds.width() <= 0.0 || bounds.height() <= 0.0 {
        return None;
    }
    let f = crate::pathgrad::focus_rect(bounds, focus);
    if !f.is_finite() {
        return None;
    }
    let b = bounds;
    let mut wedges = Vec::with_capacity(4);
    if f.y0 - b.y0 > MIN_ROOM {
        wedges.push(Wedge {
            side: Side::Top,
            quad: [Point::new(b.x0, b.y0), Point::new(b.x1, b.y0), Point::new(f.x1, f.y0), Point::new(f.x0, f.y0)],
            start: Point::new(f.x0, f.y0),
            end: Point::new(f.x0, b.y0),
        });
    }
    if b.x1 - f.x1 > MIN_ROOM {
        wedges.push(Wedge {
            side: Side::Right,
            quad: [Point::new(b.x1, b.y0), Point::new(b.x1, b.y1), Point::new(f.x1, f.y1), Point::new(f.x1, f.y0)],
            start: Point::new(f.x1, f.y0),
            end: Point::new(b.x1, f.y0),
        });
    }
    if b.y1 - f.y1 > MIN_ROOM {
        wedges.push(Wedge {
            side: Side::Bottom,
            quad: [Point::new(b.x1, b.y1), Point::new(b.x0, b.y1), Point::new(f.x0, f.y1), Point::new(f.x1, f.y1)],
            start: Point::new(f.x0, f.y1),
            end: Point::new(f.x0, b.y1),
        });
    }
    if f.x0 - b.x0 > MIN_ROOM {
        wedges.push(Wedge {
            side: Side::Left,
            quad: [Point::new(b.x0, b.y1), Point::new(b.x0, b.y0), Point::new(f.x0, f.y0), Point::new(f.x0, f.y1)],
            start: Point::new(f.x0, f.y0),
            end: Point::new(b.x0, f.y0),
        });
    }
    Some(Geometry { bounds, focus: f, wedges })
}

/// Fill `path` (under the canvas's current transform) with a `rect` path gradient of `stops`
/// (sorted and expanded, see `ramp::expand`) over `bounds`, faded by `alpha`, as vector paint.
pub(crate) fn fill_vector(ctx: &mut dyn Canvas, focus: [f64; 4], stops: &[(f64, Rgba)], bounds: Rect, path: &BezPath, alpha: f64) {
    let Some(g) = geometry(bounds, focus) else { return };
    let Some(first) = stops.first().map(|s| s.1) else { return };
    let a = alpha.clamp(0.0, 1.0);
    let opaque = stops.iter().all(|s| s.1.a == 255);
    let linear = |w: &Wedge, fade_by: f64| Paint::Linear {
        start: w.start,
        end: w.end,
        stops: stops.iter().map(|(o, c)| (o.clamp(0.0, 1.0) as f32, fade(*c, fade_by))).collect(),
    };
    if opaque {
        // Opaque colours overlap without showing: the top wedge's gradient covers the whole box
        // (padding gives F and everything below it the first colour), the bottom one the band
        // below F, and the side wedges go on top. Every edge then lies over the colour it meets,
        // so no seam shows. A uniform fade applies to the group as a whole.
        ctx.push_layer(Some(path), (a < 1.0).then_some(a as f32));
        match g.wedge(Side::Top) {
            Some(w) => ctx.set_paint(linear(w, 1.0)),
            None => ctx.set_paint(first),
        }
        ctx.fill_path(&g.bounds.to_path(0.1));
        if let Some(w) = g.wedge(Side::Bottom) {
            ctx.set_paint(linear(w, 1.0));
            ctx.fill_path(&Rect::new(g.bounds.x0, g.focus.y1, g.bounds.x1, g.bounds.y1).to_path(0.1));
        }
        for side in [Side::Left, Side::Right] {
            if let Some(w) = g.wedge(side) {
                ctx.set_paint(linear(w, 1.0));
                ctx.fill_path(&w.path());
            }
        }
        ctx.pop_layer();
        return;
    }
    // Translucent stops: overlaps would darken, so each part is drawn once, edge to edge.
    ctx.push_clip_layer(path);
    if g.focus.width() > 0.0 && g.focus.height() > 0.0 {
        ctx.set_paint(fade(first, a));
        ctx.fill_path(&g.focus.to_path(0.1));
    }
    for w in &g.wedges {
        ctx.set_paint(linear(w, a));
        ctx.fill_path(&w.path());
    }
    ctx.pop_layer();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn agrees(bounds: Rect, focus: [f64; 4], wedges: usize) {
        let g = geometry(bounds, focus).unwrap();
        assert_eq!(g.wedges.len(), wedges, "{focus:?}");
        let n = 37;
        for j in 0..=n {
            for i in 0..=n {
                let p =
                    Point::new(bounds.x0 + bounds.width() * f64::from(i) / f64::from(n), bounds.y0 + bounds.height() * f64::from(j) / f64::from(n));
                let want = crate::pathgrad::position("rect", bounds, focus, &[], p);
                let got = g.position(p);
                assert!((want - got).abs() < 1e-9, "{focus:?} at {p:?}: pathgrad {want}, wedges {got}");
                // The one wedge drawn over p (or F) gives the same: check each wedge holding p.
                for w in g.wedges.iter().filter(|w| w.contains(p)) {
                    assert!((w.position(p).clamp(0.0, 1.0) - want).abs() < 1e-9, "{:?} at {p:?}", w.side);
                }
            }
        }
    }

    #[test]
    fn wedges_match_the_pixel_rule() {
        let b = Rect::new(10.0, 20.0, 290.0, 220.0);
        agrees(b, [0.5, 0.5, 0.5, 0.5], 4);
        agrees(b, [0.0, 0.0, 1.0, 1.0], 2);
        agrees(b, [1.0, 1.0, 0.0, 0.0], 2);
        agrees(b, [0.0, 1.0, 1.0, 0.0], 2);
        agrees(b, [0.3, 0.3, 0.3, 0.3], 4);
        agrees(b, [0.1, 0.6, 0.25, 0.05], 4);
        agrees(b, [0.0, 0.2, 0.5, 0.3], 3);
        // Crossed insets collapse to a point, as in `pathgrad`.
        agrees(b, [0.8, 0.1, 0.6, 0.2], 4);
    }

    #[test]
    fn a_corner_focus_keeps_only_the_far_sides() {
        let g = geometry(Rect::new(0.0, 0.0, 300.0, 200.0), [0.0, 0.0, 1.0, 1.0]).unwrap();
        let sides: Vec<Side> = g.wedges.iter().map(|w| w.side).collect();
        assert_eq!(sides, [Side::Right, Side::Bottom]);
    }

    #[test]
    fn empty_or_broken_boxes_have_no_geometry() {
        assert!(geometry(Rect::new(0.0, 0.0, 0.0, 10.0), [0.5; 4]).is_none());
        assert!(geometry(Rect::new(0.0, 0.0, f64::NAN, 10.0), [0.5; 4]).is_none());
        assert!(geometry(Rect::new(0.0, 0.0, 10.0, 10.0), [f64::NAN; 4]).is_none());
    }
}
