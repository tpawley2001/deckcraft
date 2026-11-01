//! 3-D column and bar charts (`c:bar3DChart`, ECMA-376 §21.2.2.16): the plot is a box seen
//! through `c:view3D` (§21.2.2.228), with a back wall, a side wall and a floor, value gridlines on
//! the walls, and every bar a box (front face in the series colour, top lighter, side darker).
//! A `standard` grouping puts each series in its own row going back in depth.

use deckcraft_color::Rgba;
use deckcraft_model::chart::{Chart, View3d, axis_scale};
use deckcraft_model::resolve::Ctx;
use deckcraft_model::text::{Align, Anchor};
use kurbo::{Affine, BezPath, Point, Rect};
use vello_cpu::RenderContext;

use crate::chart::{LabelStyle, Paint, bar_data_label, bar_outline, bar_paint, clamp_soft, label, positive_span};
use crate::color;

type V3 = [f64; 3];

fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// How world points (x right, y up, z going back) reach the page before fitting: a turned and
/// tilted camera, with perspective when it has a field of view, or an oblique view that keeps the
/// front faces square (`c:rAngAx`).
struct Camera {
    right: V3,
    up: V3,
    /// The direction the camera looks in.
    forward: V3,
    centre: V3,
    /// Distance from the scene's centre, for a perspective view.
    dist: Option<f64>,
    /// Page offset of one unit of depth, for an oblique view.
    oblique: Option<(f64, f64)>,
}

impl Camera {
    fn new(v: &View3d, centre: V3, radius: f64) -> Camera {
        let fin = |x: f64, d: f64| if x.is_finite() { x } else { d };
        let a = fin(v.rot_y, 20.0).to_radians();
        let b = fin(v.rot_x, 15.0).clamp(-90.0, 90.0).to_radians();
        let (sa, ca, sb, cb) = (a.sin(), a.cos(), b.sin(), b.cos());
        if v.right_angle_axes {
            let (ox, oy) = (sa * cb.abs().max(0.3), sb);
            let len = (ox * ox + oy * oy + 1.0).sqrt();
            return Camera {
                right: [1.0, 0.0, 0.0],
                up: [0.0, 1.0, 0.0],
                forward: [-ox / len, -oy / len, 1.0 / len],
                centre,
                dist: None,
                oblique: Some((ox, oy)),
            };
        }
        // Field of view in degrees: the file counts half-degrees.
        let fov = (fin(v.perspective, 30.0).clamp(0.0, 240.0) / 2.0).to_radians();
        let dist = (fov > 0.01).then(|| radius / (fov / 2.0).tan().max(1e-3) + radius);
        Camera { right: [ca, 0.0, sa], up: [-sa * sb, cb, ca * sb], forward: [-sa * cb, -sb, ca * cb], centre, dist, oblique: None }
    }

    /// Page position (y up, unfitted) of world point `p`.
    fn project(&self, p: V3) -> (f64, f64) {
        let q = sub(p, self.centre);
        if let Some((ox, oy)) = self.oblique {
            return (q[0] + q[2] * ox, q[1] + q[2] * oy);
        }
        let (x, y) = (dot(q, self.right), dot(q, self.up));
        match self.dist {
            Some(d) => {
                let k = d / (d + dot(q, self.forward)).max(d * 0.05);
                (x * k, y * k)
            }
            None => (x, y),
        }
    }

    /// How far `p` is from the camera along its view (larger is further).
    fn depth(&self, p: V3) -> f64 {
        dot(sub(p, self.centre), self.forward)
    }

    /// Whether a face through `p` with outward normal `n` faces the camera.
    fn faces(&self, n: V3, p: V3) -> bool {
        match self.dist {
            Some(d) => {
                let eye = [self.centre[0] - self.forward[0] * d, self.centre[1] - self.forward[1] * d, self.centre[2] - self.forward[2] * d];
                dot(n, sub(p, eye)) < 0.0
            }
            None => dot(n, self.forward) < 0.0,
        }
    }
}

/// `c` mixed towards white (`t` > 0) or black (`t` < 0) by `|t|`.
fn shade(c: Rgba, t: f64) -> Rgba {
    let f = |v: u8| {
        let v = f64::from(v);
        (if t >= 0.0 { v + (255.0 - v) * t } else { v * (1.0 + t) }).round().clamp(0.0, 255.0) as u8
    };
    Rgba { r: f(c.r), g: f(c.g), b: f(c.b), a: c.a }
}

/// One bar: its box in world units, colours, outline and data label.
struct Bar3 {
    lo: V3,
    hi: V3,
    paint: Option<Rgba>,
    outline: Option<(Rgba, f64)>,
    label: Option<String>,
    /// Painter's order: the depth of its footprint, then of its own centre.
    key: (f64, f64),
}

/// Draws a 3-D column or bar chart into `area` (the chart's space left after title, legend and
/// axis titles).
pub(crate) fn draw(ctx: &mut RenderContext, rctx: &Ctx, c: &Chart, m: Affine, area: Rect, base: f64, text_col: Rgba) {
    let view = c.view3d.clone().unwrap_or_default();
    let horiz = c.kind.horizontal();
    let stacked = c.kind.stacked();
    let ns = c.series.len().max(1);
    let ncat = c.categories.len().max(c.series.iter().map(|s| s.values.len()).max().unwrap_or(0)).clamp(1, 100_000);
    let rows = if view.series_rows && !stacked { ns } else { 1 };
    let axis_len = if horiz { area.width() } else { area.height() };
    let max_intervals = (axis_len / if horiz { base * 6.0 } else { base * 1.9 }).floor().clamp(2.0, 12.0) as usize;
    let (min, max, step) = c.axis_scale(false, max_intervals).unwrap_or_else(|| axis_scale(0.0, 1.0, None, None, None, max_intervals, true));
    let span = positive_span(max - min);
    let ticks: Vec<f64> = {
        let n = if step > 0.0 { (((max - min) / step).round() as i64).clamp(1, 50) } else { 1 };
        (0..=n).map(|k| min + k as f64 * step).collect()
    };

    // Label gutters around the box.
    let chars = |s: &str| s.chars().count() as f64 * base * 0.55 + base * 0.6;
    let value_w = if c.y_hidden { base * 0.5 } else { ticks.iter().map(|v| chars(&c.axis_label(false, *v))).fold(0.0, f64::max) };
    let cat_name = |i: usize| c.categories.get(i).cloned().unwrap_or_else(|| (i + 1).to_string());
    let cat_w = (0..ncat.min(1000)).map(|i| chars(&cat_name(i))).fold(0.0, f64::max);
    let series_w = if rows > 1 { c.series.iter().map(|s| chars(&s.name)).fold(0.0, f64::max) } else { base * 0.5 };
    let left = clamp_soft(if horiz { cat_w } else { value_w }, base * 0.5, area.width() * 0.3);
    let right = clamp_soft(series_w, base * 0.5, area.width() * 0.3);
    let inner = Rect::new(area.x0 + left, area.y0 + base * 0.5, area.x1 - right, area.y1 - base * 1.8);
    if inner.width() < 4.0 || inner.height() < 4.0 {
        return;
    }

    // Box sizes in category bands: a band holds its bars plus one gap; a row is as deep as
    // `depthPercent` of its bars' width, and adds `gapDepth` of that depth.
    let gap = c.gap_width.clamp(0.0, 5.0);
    let clustered = rows == 1 && !stacked && ns > 1;
    let n = if clustered { ns as f64 } else { 1.0 };
    let ov = if clustered { c.overlap.clamp(-1.0, 1.0) } else { 0.0 };
    let bar = 1.0 / (n - (n - 1.0) * ov + gap);
    let bstep = bar * (1.0 - ov);
    let group = bar + bstep * (n - 1.0);
    let fin = |x: f64, d: f64| if x.is_finite() { x } else { d };
    // Side-by-side series share one row, as deep as their group is wide.
    let bar_depth = group * fin(view.depth_percent, 100.0).clamp(20.0, 2000.0) / 100.0;
    let pitch = bar_depth * (1.0 + fin(view.gap_depth, 150.0).clamp(0.0, 500.0) / 100.0);
    let depth = pitch * rows as f64;
    let lc = ncat as f64;
    let aspect = (inner.height() / inner.width()).clamp(0.1, 10.0);
    let lv = if horiz { lc / aspect } else { lc * aspect };
    // World point of (category position, value position, depth).
    let wp = |cat: f64, val: f64, z: f64| if horiz { [val, cat, z] } else { [cat, val, z] };
    let cat_at = |t: f64| if c.cat_reversed { lc - t } else { t };
    let val_at = |v: f64| (v.clamp(min, max) - min) / span * lv;
    let size = wp(lc, lv, depth);
    let centre = [size[0] / 2.0, size[1] / 2.0, size[2] / 2.0];
    let radius = dot(size, size).sqrt() / 2.0;
    let cam = Camera::new(&view, centre, radius);

    // Fit the projected box into `inner`.
    let corners: Vec<(f64, f64)> = (0..8)
        .map(|k| {
            cam.project([if k & 1 == 0 { 0.0 } else { size[0] }, if k & 2 == 0 { 0.0 } else { size[1] }, if k & 4 == 0 { 0.0 } else { size[2] }])
        })
        .collect();
    let (bx0, bx1) = corners.iter().fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p.0), b.max(p.0)));
    let (by0, by1) = corners.iter().fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p.1), b.max(p.1)));
    let s = (inner.width() / positive_span(bx1 - bx0)).min(inner.height() / positive_span(by1 - by0));
    let ox = inner.x0 + (inner.width() - (bx1 - bx0) * s) / 2.0;
    let oy = inner.y0 + (inner.height() - (by1 - by0) * s) / 2.0;
    let page = |p: V3| {
        let (x, y) = cam.project(p);
        Point::new(ox + (x - bx0) * s, oy + (by1 - y) * s)
    };
    let poly = |pts: &[V3]| {
        let mut p = BezPath::new();
        for (k, q) in pts.iter().enumerate() {
            if k == 0 { p.move_to(page(*q)) } else { p.line_to(page(*q)) }
        }
        p.close_path();
        p
    };

    // The walls whose inside faces the camera: the back one, the side one across the category
    // axis and the floor across the value axis.
    let side_c = if cam.faces(if horiz { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] }, wp(0.0, 0.0, 0.0)) { 0.0 } else { lc };
    let floor_v = if cam.faces(if horiz { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] }, wp(0.0, 0.0, 0.0)) { 0.0 } else { lv };
    let back_z = if cam.faces([0.0, 0.0, -1.0], wp(0.0, 0.0, depth)) { depth } else { 0.0 };
    if let Some(f) = &c.plot_fill {
        if let deckcraft_model::style::Fill::Solid { color: cc } = f {
            let fc = rctx.color(cc, None);
            ctx.set_transform(m);
            ctx.set_paint(color(fc, 1.0));
            for wall in [
                [wp(0.0, 0.0, back_z), wp(lc, 0.0, back_z), wp(lc, lv, back_z), wp(0.0, lv, back_z)],
                [wp(side_c, 0.0, 0.0), wp(side_c, 0.0, depth), wp(side_c, lv, depth), wp(side_c, lv, 0.0)],
                [wp(0.0, floor_v, 0.0), wp(lc, floor_v, 0.0), wp(lc, floor_v, depth), wp(0.0, floor_v, depth)],
            ] {
                ctx.fill_path(&poly(&wall));
            }
        }
    }
    if c.gridlines {
        let mut g = BezPath::new();
        for &t in &ticks {
            let v = val_at(t);
            g.move_to(page(wp(0.0, v, back_z)));
            g.line_to(page(wp(lc, v, back_z)));
            g.move_to(page(wp(side_c, v, 0.0)));
            g.line_to(page(wp(side_c, v, depth)));
        }
        ctx.set_transform(m);
        ctx.set_paint(color(Rgba::rgb(0xD9, 0xD9, 0xD9), 1.0));
        ctx.set_stroke(kurbo::Stroke::new(0.75));
        ctx.stroke_path(&g);
    }

    // The bars, in data units first (as the 2-D chart stacks them), then as boxes.
    let base_v = val_at(clamp_soft(0.0, min, max));
    let mut bars: Vec<Bar3> = vec![];
    for i in 0..ncat {
        let total: f64 = if c.kind.percent() {
            c.series.iter().map(|s| s.values.get(i).copied().flatten().unwrap_or(0.0).abs()).sum::<f64>().max(1e-9)
        } else {
            1.0
        };
        let (mut pos_acc, mut neg_acc) = (0.0, 0.0);
        for (si, s) in c.series.iter().enumerate() {
            let Some(raw) = s.values.get(i).copied().flatten().filter(|v| v.is_finite()) else { continue };
            let v = raw / total;
            let (a, b) = if stacked {
                if v >= 0.0 {
                    pos_acc += v;
                    (pos_acc - v, pos_acc)
                } else {
                    neg_acc += v;
                    (neg_acc, neg_acc - v)
                }
            } else {
                (0.0f64.min(v), 0.0f64.max(v))
            };
            let start = i as f64 + (1.0 - group) / 2.0 + if clustered { bstep * si as f64 } else { 0.0 };
            let (c0, c1) = (cat_at(start), cat_at(start + bar));
            let row = if rows > 1 { si } else { 0 };
            let z0 = row as f64 * pitch + (pitch - bar_depth) / 2.0;
            let p0 = wp(c0.min(c1), val_at(a), z0);
            let p1 = wp(c0.max(c1), val_at(b), z0 + bar_depth);
            let mid = |a: f64, b: f64| (a + b) / 2.0;
            let foot = wp(mid(c0, c1), base_v, z0 + bar_depth / 2.0);
            let ctr = [mid(p0[0], p1[0]), mid(p0[1], p1[1]), mid(p0[2], p1[2])];
            let paint = match bar_paint(rctx, c, si, i, s) {
                Paint::Color(x) => Some(x),
                Paint::Pattern(_, fg, _) => Some(fg),
                Paint::Nothing => None,
            };
            bars.push(Bar3 {
                lo: p0,
                hi: p1,
                paint,
                outline: bar_outline(rctx, s).filter(|o| o.1 > 0.0),
                label: bar_data_label(c, c.kind, s, i),
                key: (cam.depth(foot), cam.depth(ctr)),
            });
        }
    }
    // Back to front.
    bars.sort_by(|a, b| b.key.0.total_cmp(&a.key.0).then(b.key.1.total_cmp(&a.key.1)));
    let mut labels: Vec<(String, Point)> = vec![];
    for b in &bars {
        let ([x0, y0, z0], [x1, y1, z1]) = (b.lo, b.hi);
        // Outward normal, a point on the face, its corners and its shade.
        let faces: [(V3, [V3; 4], f64); 6] = [
            ([0.0, 0.0, -1.0], [[x0, y0, z0], [x1, y0, z0], [x1, y1, z0], [x0, y1, z0]], 0.0),
            ([0.0, 0.0, 1.0], [[x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1]], 0.0),
            ([0.0, 1.0, 0.0], [[x0, y1, z0], [x1, y1, z0], [x1, y1, z1], [x0, y1, z1]], 0.2),
            ([0.0, -1.0, 0.0], [[x0, y0, z0], [x1, y0, z0], [x1, y0, z1], [x0, y0, z1]], 0.2),
            ([1.0, 0.0, 0.0], [[x1, y0, z0], [x1, y1, z0], [x1, y1, z1], [x1, y0, z1]], -0.25),
            ([-1.0, 0.0, 0.0], [[x0, y0, z0], [x0, y1, z0], [x0, y1, z1], [x0, y0, z1]], -0.25),
        ];
        ctx.set_transform(m);
        for (n, pts, t) in &faces {
            if !cam.faces(*n, pts[0]) {
                continue;
            }
            let path = poly(pts);
            if let Some(fc) = b.paint {
                ctx.set_paint(color(shade(fc, *t), 1.0));
                ctx.fill_path(&path);
            }
            if let Some((oc, ow)) = b.outline {
                ctx.set_paint(color(oc, 1.0));
                ctx.set_stroke(kurbo::Stroke::new(ow));
                ctx.stroke_path(&path);
            }
        }
        if let Some(t) = &b.label {
            let at = if stacked {
                page([(x0 + x1) / 2.0, (y0 + y1) / 2.0, z0])
            } else if horiz {
                page([x1, (y0 + y1) / 2.0, z0])
            } else {
                page([(x0 + x1) / 2.0, y1, z0])
            };
            labels.push((t.clone(), at));
        }
    }

    let style = |align, anchor| LabelStyle { size: base, align, anchor, col: text_col, bold: false };
    // Value labels up the front edge of the side wall (along the front of the floor for bars).
    if !c.y_hidden {
        for &t in &ticks {
            let p = page(wp(0.0, val_at(t), 0.0));
            let text = c.axis_label(false, t);
            if horiz {
                label(
                    ctx,
                    rctx,
                    m,
                    &text,
                    Rect::new(p.x - base * 4.0, p.y + base * 0.3, p.x + base * 4.0, p.y + base * 1.6),
                    style(Align::Center, Anchor::Top),
                );
            } else {
                label(ctx, rctx, m, &text, Rect::new(p.x - left, p.y - base, p.x - base * 0.3, p.y + base), style(Align::Right, Anchor::Middle));
            }
        }
    }
    // Category labels along the front edge of the floor (of the side wall for bars).
    for i in 0..ncat.min(1000) {
        let name = cat_name(i);
        if name.is_empty() {
            continue;
        }
        let p = page(wp(cat_at(i as f64 + 0.5), 0.0, 0.0));
        if horiz {
            label(ctx, rctx, m, &name, Rect::new(p.x - left, p.y - base, p.x - base * 0.3, p.y + base), style(Align::Right, Anchor::Middle));
        } else {
            let half = (inner.width() / lc).max(base * 2.0) / 2.0;
            label(ctx, rctx, m, &name, Rect::new(p.x - half, p.y + base * 0.3, p.x + half, p.y + base * 1.6), style(Align::Center, Anchor::Top));
        }
    }
    // Series labels on the right, one per depth row.
    if rows > 1 {
        for (si, sr) in c.series.iter().enumerate() {
            let z = si as f64 * pitch + pitch / 2.0;
            let p = page([size[0], 0.0, z]);
            label(
                ctx,
                rctx,
                m,
                &sr.name,
                Rect::new(p.x + base * 0.4, p.y - base, p.x + right + base, p.y + base),
                style(Align::Left, Anchor::Middle),
            );
        }
    }
    for (t, p) in labels {
        label(
            ctx,
            rctx,
            m,
            &t,
            Rect::new(p.x - base * 4.0, p.y - base * 1.4, p.x + base * 4.0, p.y),
            LabelStyle { size: base * 0.9, ..style(Align::Center, Anchor::Bottom) },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_view_from_above_right_shows_top_right_and_front() {
        let cam = Camera::new(&View3d::default(), [0.5, 0.5, 0.5], 1.0);
        let p = [0.5, 0.5, 0.5];
        assert!(cam.faces([0.0, 0.0, -1.0], [0.5, 0.5, 0.0]), "front");
        assert!(cam.faces([0.0, 1.0, 0.0], [0.5, 1.0, 0.5]), "top");
        assert!(cam.faces([1.0, 0.0, 0.0], [1.0, 0.5, 0.5]), "right");
        assert!(!cam.faces([-1.0, 0.0, 0.0], [0.0, 0.5, 0.5]), "left");
        let (bx, by) = cam.project([0.5, 0.5, 1.0]);
        let (fx, fy) = cam.project(p);
        assert!(bx > fx && by > fy, "further back is higher and to the right");
    }

    #[test]
    fn right_angle_axes_keep_the_front_square() {
        let v = View3d { right_angle_axes: true, ..Default::default() };
        let cam = Camera::new(&v, [0.0; 3], 1.0);
        let (a, b) = (cam.project([0.0, 0.0, 0.0]), cam.project([1.0, 0.0, 0.0]));
        assert!((a.1 - b.1).abs() < 1e-12);
    }

    #[test]
    fn shades() {
        let c = Rgba::rgb(100, 100, 100);
        assert_eq!(shade(c, 0.2).r, 131);
        assert_eq!(shade(c, -0.25).r, 75);
    }
}
