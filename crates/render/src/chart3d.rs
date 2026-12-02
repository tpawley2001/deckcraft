//! 3-D column and bar charts (`c:bar3DChart`, ECMA-376 §21.2.2.16): the plot is a box seen
//! through `c:view3D` (§21.2.2.228), with a back wall, a side wall and a floor, value gridlines on
//! the walls, and every bar a box (front face in the series colour, top darker, side darker still).
//! A `standard` grouping puts each series in its own row going back in depth.
//!
//! 3-D area charts (`c:area3DChart`, §21.2.2.4) share the box: every series (every band of a
//! stack) is its 2-D area extruded in depth, the front face in the series colour and the top and
//! end faces darker.

use crate::canvas::Canvas;
use deckcraft_color::Rgba;
use deckcraft_model::chart::{Chart, ChartType, View3d, axis_scale, value_axis_max_intervals, value_axis_max_intervals_3d};
use deckcraft_model::resolve::Ctx;
use deckcraft_model::text::{Align, Anchor};
use kurbo::{Affine, BezPath, Point, Rect};

use crate::chart::{
    IMPLICIT_LINE, IMPLICIT_TICK, LabelStyle, Paint, bar_data_label, bar_outline, bar_paint, chart_line, clamp_soft, label, positive_span,
    series_fill,
};
use crate::color;

type V3 = [f64; 3];

/// How much further than the 2-D tick-and-gap distance (`IMPLICIT_TICK` + 0.3 em) the 3-D plot's
/// axis labels stand from their axis line, in ems of the label text. Measured on PowerPoint's PDF
/// export of its default 3-D clustered column chart (18 pt text, 648 x 356.37 pt frame, rotX 15,
/// rotY 20, perspective 30): the value labels end 4 pt further left of the side wall's front edge,
/// the category labels start ~6 pt further below the floor's front edge and the depth (series)
/// labels start 3 pt further right of the series axis than they did at the 2-D distance.
const EDGE_LABEL_EXTRA_EM: f64 = 4.0 / 18.0;
const FLOOR_LABEL_EXTRA_EM: f64 = 0.3;
const SERIES_LABEL_EXTRA_EM: f64 = 3.0 / 18.0;

/// The room kept under the floor's front edge for its label row, in ems (from the tick-and-gap
/// distance on): the row's extra gap ([`FLOOR_LABEL_EXTRA_EM`]) and its 1.3 em label box. Fitted
/// on the same PowerPoint chart, where the floor's front edge sits ~1 pt lower than with the
/// older 1.7 em room; the box (front row within ~1.5 pt) stays where PowerPoint draws it.
const UNDER_FLOOR_ROOM_EM: f64 = 1.633;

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
        // Field of view in degrees: the file counts half-degrees. The camera stands where the
        // box's bounding sphere spans the whole angle from the view's centre, which foreshortens
        // the box as PowerPoint does.
        let fov = (fin(v.perspective, 30.0).clamp(0.0, 240.0) / 2.0).to_radians();
        let dist = (fov > 0.01).then(|| radius / fov.tan().max(1e-3) + radius);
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
pub(crate) fn shade(c: Rgba, t: f64) -> Rgba {
    let f = |v: u8| {
        let v = f64::from(v);
        (if t >= 0.0 { v + (255.0 - v) * t } else { v * (1.0 + t) }).round().clamp(0.0, 255.0) as u8
    };
    Rgba { r: f(c.r), g: f(c.g), b: f(c.b), a: c.a }
}

/// One bar: its box in world units, colours, outline and data label.
struct Bar3<'a> {
    lo: V3,
    hi: V3,
    paint: Option<Rgba>,
    outline: Option<crate::chart::ChartPen<'a>>,
    label: Option<String>,
    /// Painter's order: the depth of its footprint, then of its own centre.
    key: (f64, f64),
}

/// The laid-out plot: its view, sizes in world units and how world points reach the page.
struct Scene<'a> {
    c: &'a Chart,
    horiz: bool,
    stacked: bool,
    ncat: usize,
    /// Depth rows: one per series for `standard` grouping, else one.
    rows: usize,
    /// (min, max) of the value axis and its tick values.
    min: f64,
    max: f64,
    ticks: Vec<f64>,
    /// A bar's width, the step between side-by-side bars and their group's width, in bands.
    bar: f64,
    bstep: f64,
    group: f64,
    clustered: bool,
    bar_depth: f64,
    pitch: f64,
    /// World extents along the categories, the values and the depth.
    lc: f64,
    lv: f64,
    depth: f64,
    cam: Camera,
    /// Fit of the projected box: the scale and the page offset.
    fit: (f64, f64, f64),
    /// Room for the labels left of the box's front-left edge and right of its series axis.
    left: f64,
    right: f64,
}

impl Scene<'_> {
    /// World point of (category position, value position, depth).
    fn wp(&self, cat: f64, val: f64, z: f64) -> V3 {
        if self.horiz { [val, cat, z] } else { [cat, val, z] }
    }

    fn cat_at(&self, t: f64) -> f64 {
        if self.c.cat_reversed { self.lc - t } else { t }
    }

    fn val_at(&self, v: f64) -> f64 {
        (v.clamp(self.min, self.max) - self.min) / positive_span(self.max - self.min) * self.lv
    }

    fn size(&self) -> V3 {
        self.wp(self.lc, self.lv, self.depth)
    }

    fn page(&self, p: V3) -> Point {
        let (x, y) = self.cam.project(p);
        let (s, ox, oy) = self.fit;
        Point::new(ox + x * s, oy - y * s)
    }

    fn poly(&self, pts: &[V3]) -> BezPath {
        let mut p = BezPath::new();
        for (k, q) in pts.iter().enumerate() {
            if k == 0 { p.move_to(self.page(*q)) } else { p.line_to(self.page(*q)) }
        }
        p.close_path();
        p
    }

    fn cat_name(&self, i: usize) -> String {
        if i < self.c.categories.len() { self.c.category_label(i) } else { (i + 1).to_string() }
    }
}

/// Lays out chart `c` in `area`; `None` when there is no room.
fn layout(c: &Chart, area: Rect, base: f64) -> Option<Scene<'_>> {
    let horiz = c.kind.horizontal();
    let axis_len = if horiz { area.width() } else { area.height() };
    let sc = layout_with_intervals(c, area, base, value_axis_max_intervals(axis_len, base, horiz), false)?;
    if !horiz && !c.view3d.clone().unwrap_or_default().right_angle_axes {
        let bottom = sc.page(sc.wp(0.0, 0.0, 0.0));
        let top = sc.page(sc.wp(0.0, sc.lv, 0.0));
        let max_intervals = value_axis_max_intervals_3d(bottom.distance(top), base);
        // Fit once more with the new labels: their widths can change the left margin.
        // Do not iterate, so a margin change cannot oscillate between automatic units.
        return layout_with_intervals(c, area, base, max_intervals, true);
    }
    Some(sc)
}

fn layout_with_intervals(c: &Chart, area: Rect, base: f64, max_intervals: usize, projected: bool) -> Option<Scene<'_>> {
    let view = c.view3d.clone().unwrap_or_default();
    let horiz = c.kind.horizontal();
    let stacked = c.kind.stacked();
    let ns = c.series.len().max(1);
    let ncat = c.categories.len().max(c.series.iter().map(|s| s.values.len()).max().unwrap_or(0)).clamp(1, 100_000);
    // A surface chart always has a row per series (its series axis).
    let rows = if (view.series_rows && !stacked) || c.kind == ChartType::Surface { ns } else { 1 };
    let scale = c.axis_scale(false, max_intervals);
    // Column scaling chooses a unit with 5% headroom before removing that headroom. Allow
    // its temporary padded range one extra interval, but only keep the finer unit when the
    // final range fits the projected label budget (e.g. 0..5 by 1 in five intervals).
    let scale = if projected && matches!(c.kind, ChartType::Column | ChartType::StackedColumn) {
        c.axis_scale(false, max_intervals + 1).filter(|(min, max, step)| *step > 0.0 && (max - min) / step <= max_intervals as f64 + 1e-9).or(scale)
    } else {
        scale
    };
    let (min, max, step) = scale.unwrap_or_else(|| axis_scale(0.0, 1.0, None, None, None, max_intervals, true));
    let n_ticks = if step > 0.0 { (((max - min) / step).round() as i64).clamp(1, 50) } else { 1 };
    let ticks: Vec<f64> = (0..=n_ticks).map(|k| min + k as f64 * step).collect();

    // Room for the labels: the front-left edge carries the value labels (the category labels for
    // bars), the front floor edge the others, and the series axis the series names; each sits a
    // tick mark and a small gap away from its axis.
    let off = IMPLICIT_TICK + base * 0.3;
    let text_w = |s: &str| s.chars().count() as f64 * base * 0.55;
    let value_w = if c.y_hidden { 0.0 } else { ticks.iter().map(|v| text_w(&c.axis_label(false, *v))).fold(0.0, f64::max) };
    let cat_w = (0..ncat.min(1000)).map(|i| text_w(&c.category_label(i))).fold(0.0, f64::max);
    let series_w = if rows > 1 && !c.series_axis_hidden { c.series.iter().map(|s| text_w(&s.name)).fold(0.0, f64::max) } else { 0.0 };
    let left = clamp_soft(off + if horiz { cat_w } else { value_w }, base * 0.5, area.width() * 0.3);
    let right = off + series_w;
    let margins = Margins {
        pad: base * 0.5,
        left,
        // One row of labels under the floor's front edge.
        below: off + base * UNDER_FLOOR_ROOM_EM,
        // The series names start right of the series axis; they may run on into the pad.
        series: if rows > 1 && !c.series_axis_hidden { off + base } else { 0.0 },
    };

    // Box sizes in category bands: a band holds its bars plus one gap; a depth row is
    // `depthPercent` of a band deep (§21.2.2.48 counts the depth against the chart's base, so the
    // gap width doesn't change it), its bars and a `gapDepth` of their depth.
    let gap = c.gap_width.clamp(0.0, 5.0);
    let clustered = rows == 1 && !stacked && ns > 1;
    let n = if clustered { ns as f64 } else { 1.0 };
    let ov = if clustered { c.overlap.clamp(-1.0, 1.0) } else { 0.0 };
    let bar = 1.0 / (n - (n - 1.0) * ov + gap);
    let bstep = bar * (1.0 - ov);
    let group = bar + bstep * (n - 1.0);
    let fin = |x: f64, d: f64| if x.is_finite() { x } else { d };
    // Side-by-side series share one row.
    let pitch = fin(view.depth_percent, 100.0).clamp(20.0, 2000.0) / 100.0;
    // A surface is one sheet, not rows of bars: its depth is `depthPercent` of the chart's width
    // (§21.2.2.48), shared by its rows.
    let pitch = if c.kind == ChartType::Surface { pitch * ncat as f64 / rows as f64 } else { pitch };
    let bar_depth = pitch / (1.0 + fin(view.gap_depth, 150.0).clamp(0.0, 500.0) / 100.0);
    let lc = ncat as f64;
    let depth = pitch * rows as f64;
    let size_of = |lv: f64| if horiz { [lv, lc, depth] } else { [lc, lv, depth] };

    // The value extent is free (PowerPoint scales the height to the plot area): pick the one whose
    // projected box, with its labels, fills `area` across and down at the same scale.
    let fits = |lv: f64| fit_box(&view, size_of(lv), area, &margins);
    let excess = |lv: f64| fits(lv).map_or(0.0, |f| f.across - f.down);
    let (mut lo, mut hi) = ((lc * 0.05).ln(), (lc * 20.0).ln());
    let lo_sign = excess(lo.exp()) > 0.0;
    for _ in 0..48 {
        let mid = (lo + hi) / 2.0;
        if (excess(mid.exp()) > 0.0) == lo_sign {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let lv = ((lo + hi) / 2.0).exp();
    let f = fits(lv)?;
    let cam = f.cam;
    Some(Scene {
        c,
        horiz,
        stacked,
        ncat,
        rows,
        min,
        max,
        ticks,
        bar,
        bstep,
        group,
        clustered,
        bar_depth,
        pitch,
        lc,
        lv,
        depth,
        cam,
        fit: (f.scale, f.x, f.y),
        left,
        right,
    })
}

/// Page room around the projected box: `pad` on every side of it, `left` left of its front-left
/// edge, `below` under its front floor edge and `series` right of its series axis.
struct Margins {
    pad: f64,
    left: f64,
    below: f64,
    series: f64,
}

/// A box fitted to the page: its camera, the largest scales across and down that keep it and its
/// margins inside the area, and the page offset at the smaller one.
struct Fit {
    cam: Camera,
    across: f64,
    down: f64,
    scale: f64,
    x: f64,
    y: f64,
}

/// The largest scale that keeps every point at unscaled position `u` with room `before` and
/// `after` it inside `0..len`; `None` when nothing fits.
fn fit_axis(pts: &[(f64, f64, f64)], len: f64) -> Option<f64> {
    let mut s = f64::MAX;
    for &(ui, before, _) in pts {
        for &(uj, _, after) in pts {
            if uj - ui > 1e-9 {
                s = s.min((len - before - after) / (uj - ui));
            }
        }
    }
    (s.is_finite() && s > 0.0).then_some(s)
}

/// The offset that centres the points of [`fit_axis`] in `0..len` at scale `s`.
fn centre_axis(pts: &[(f64, f64, f64)], len: f64, s: f64) -> f64 {
    let lo = pts.iter().map(|&(u, before, _)| before - u * s).fold(f64::MIN, f64::max);
    let hi = pts.iter().map(|&(u, _, after)| len - after - u * s).fold(f64::MAX, f64::min);
    (lo + hi) / 2.0
}

/// Fits a box of world `size` seen through `view` into `area`.
fn fit_box(view: &View3d, size: V3, area: Rect, m: &Margins) -> Option<Fit> {
    let cam = Camera::new(view, [size[0] / 2.0, size[1] / 2.0, size[2] / 2.0], dot(size, size).sqrt() / 2.0);
    // Each point with its room (left, right, above, below).
    let mut pts: Vec<(V3, [f64; 4])> = (0..8)
        .map(|k| {
            let p = [if k & 1 == 0 { 0.0 } else { size[0] }, if k & 2 == 0 { 0.0 } else { size[1] }, if k & 4 == 0 { 0.0 } else { size[2] }];
            (p, [m.pad; 4])
        })
        .collect();
    pts.push(([0.0, 0.0, 0.0], [m.left, 0.0, 0.0, m.below]));
    pts.push(([size[0], 0.0, 0.0], [0.0, m.series, 0.0, m.below]));
    pts.push(([size[0], 0.0, size[2]], [0.0, m.series, 0.0, 0.0]));
    let proj: Vec<((f64, f64), [f64; 4])> = pts.iter().map(|(p, r)| (cam.project(*p), *r)).collect();
    let across: Vec<(f64, f64, f64)> = proj.iter().map(|((x, _), r)| (*x, r[0], r[1])).collect();
    let down: Vec<(f64, f64, f64)> = proj.iter().map(|((_, y), r)| (-*y, r[2], r[3])).collect();
    let sx = fit_axis(&across, area.width())?;
    let sy = fit_axis(&down, area.height())?;
    let scale = sx.min(sy);
    let (x, y) = (area.x0 + centre_axis(&across, area.width(), scale), area.y0 + centre_axis(&down, area.height(), scale));
    Some(Fit { cam, across: sx, down: sy, scale, x, y })
}

/// Draws a 3-D column, bar or area chart into `area` (the chart's space left after title, legend
/// and axis titles).
pub(crate) fn draw(ctx: &mut dyn Canvas, rctx: &Ctx, c: &Chart, m: Affine, area: Rect, base: f64, text_col: Rgba) {
    let Some(sc) = layout(c, area, base) else { return };
    draw_walls(ctx, rctx, &sc, m);
    if c.kind == ChartType::Surface {
        draw_surface(ctx, rctx, &sc, m);
        draw_axes(ctx, rctx, &sc, m);
        draw_axis_labels(ctx, rctx, &sc, m, base, text_col);
        return;
    }
    if is_area(c.kind) {
        let mut slabs = collect_slabs(rctx, &sc);
        // Back to front; the bands of a stack from the bottom up.
        slabs.sort_by(|a, b| b.key.total_cmp(&a.key));
        for slab in &slabs {
            draw_slab(ctx, &sc, m, slab);
        }
        draw_axes(ctx, rctx, &sc, m);
        draw_axis_labels(ctx, rctx, &sc, m, base, text_col);
        return;
    }
    let mut bars = collect_bars(rctx, &sc);
    // Back to front.
    bars.sort_by(|a, b| b.key.0.total_cmp(&a.key.0).then(b.key.1.total_cmp(&a.key.1)));
    let labels: Vec<(String, Point)> = bars.iter().filter_map(|b| draw_box(ctx, &sc, m, b)).collect();
    draw_axes(ctx, rctx, &sc, m);
    draw_axis_labels(ctx, rctx, &sc, m, base, text_col);
    for (t, p) in labels {
        let style = LabelStyle { size: base * 0.9, align: Align::Center, anchor: Anchor::Bottom, col: text_col, bold: false };
        label(ctx, rctx, m, &t, Rect::new(p.x - base * 4.0, p.y - base * 1.4, p.x + base * 4.0, p.y), style);
    }
}

/// The walls whose inside faces the camera (the back one, the side one across the category axis
/// and the floor across the value axis): the plot fill, then the value gridlines on the back and
/// side walls, stroked with the chart's own gridline line (or the 2-D defaults).
fn draw_walls(ctx: &mut dyn Canvas, rctx: &Ctx, sc: &Scene<'_>, m: Affine) {
    let (lc, lv, depth) = (sc.lc, sc.lv, sc.depth);
    let origin = sc.wp(0.0, 0.0, 0.0);
    let side_c = if sc.cam.faces(if sc.horiz { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] }, origin) { 0.0 } else { lc };
    let floor_v = if sc.cam.faces(if sc.horiz { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] }, origin) { 0.0 } else { lv };
    let back_z = if sc.cam.faces([0.0, 0.0, -1.0], sc.wp(0.0, 0.0, depth)) { depth } else { 0.0 };
    if let Some(deckcraft_model::style::Fill::Solid { color: cc }) = &sc.c.plot_fill {
        ctx.set_transform(m);
        ctx.set_paint(color(rctx.color(cc, None), 1.0));
        for wall in [
            [sc.wp(0.0, 0.0, back_z), sc.wp(lc, 0.0, back_z), sc.wp(lc, lv, back_z), sc.wp(0.0, lv, back_z)],
            [sc.wp(side_c, 0.0, 0.0), sc.wp(side_c, 0.0, depth), sc.wp(side_c, lv, depth), sc.wp(side_c, lv, 0.0)],
            [sc.wp(0.0, floor_v, 0.0), sc.wp(lc, floor_v, 0.0), sc.wp(lc, floor_v, depth), sc.wp(0.0, floor_v, depth)],
        ] {
            ctx.fill_path(&sc.poly(&wall));
        }
    }
    let fallback = if sc.c.implicit_format { crate::chart::IMPLICIT_LINE } else { (Rgba::rgb(0xD9, 0xD9, 0xD9), 0.75) };
    let grid = if sc.c.gridlines { crate::chart::chart_line(rctx, sc.c.gridline_line.as_ref(), fallback) } else { None };
    if let Some(crate::chart::ChartPen { col: grid_col, width: grid_w, dash }) = grid {
        let mut g = BezPath::new();
        for &t in &sc.ticks {
            let v = sc.val_at(t);
            g.move_to(sc.page(sc.wp(0.0, v, back_z)));
            g.line_to(sc.page(sc.wp(lc, v, back_z)));
            g.move_to(sc.page(sc.wp(side_c, v, 0.0)));
            g.line_to(sc.page(sc.wp(side_c, v, depth)));
        }
        ctx.set_transform(m);
        ctx.set_paint(color(grid_col, 1.0));
        ctx.set_stroke(crate::chart::dashed_stroke(kurbo::Stroke::new(grid_w), dash, &g));
        ctx.stroke_path(&g);
    }
}

/// The value range (from, to) of each series' bar in category `i`, stacked as the 2-D chart stacks them.
fn bar_ranges(sc: &Scene<'_>, i: usize) -> Vec<Option<(f64, f64)>> {
    let c = sc.c;
    let total: f64 =
        if c.kind.percent() { c.series.iter().map(|s| s.values.get(i).copied().flatten().unwrap_or(0.0).abs()).sum::<f64>().max(1e-9) } else { 1.0 };
    let (mut pos_acc, mut neg_acc) = (0.0, 0.0);
    c.series
        .iter()
        .map(|s| {
            let v = s.values.get(i).copied().flatten().filter(|v| v.is_finite())? / total;
            Some(if !sc.stacked {
                (0.0f64.min(v), 0.0f64.max(v))
            } else if v >= 0.0 {
                pos_acc += v;
                (pos_acc - v, pos_acc)
            } else {
                neg_acc += v;
                (neg_acc, neg_acc - v)
            })
        })
        .collect()
}

/// Every bar as a box in world units.
fn collect_bars<'a>(rctx: &Ctx, sc: &Scene<'a>) -> Vec<Bar3<'a>> {
    let c = sc.c;
    let base_v = sc.val_at(clamp_soft(0.0, sc.min, sc.max));
    let mid = |a: f64, b: f64| (a + b) / 2.0;
    let mut bars: Vec<Bar3<'a>> = vec![];
    for i in 0..sc.ncat {
        for (si, (s, range)) in c.series.iter().zip(bar_ranges(sc, i)).enumerate() {
            let Some((a, b)) = range else { continue };
            let start = i as f64 + (1.0 - sc.group) / 2.0 + if sc.clustered { sc.bstep * si as f64 } else { 0.0 };
            let (c0, c1) = (sc.cat_at(start), sc.cat_at(start + sc.bar));
            let row = if sc.rows > 1 { si } else { 0 };
            let z0 = row as f64 * sc.pitch + (sc.pitch - sc.bar_depth) / 2.0;
            let p0 = sc.wp(c0.min(c1), sc.val_at(a), z0);
            let p1 = sc.wp(c0.max(c1), sc.val_at(b), z0 + sc.bar_depth);
            let foot = sc.wp(mid(c0, c1), base_v, z0 + sc.bar_depth / 2.0);
            let ctr = [mid(p0[0], p1[0]), mid(p0[1], p1[1]), mid(p0[2], p1[2])];
            let paint = match bar_paint(rctx, c, si, i, s, None) {
                // 3-D bars keep the flat palette colour: the chart style's gradient is 2-D only.
                Paint::Color(x) | Paint::Gradient(_, _, x) => Some(x),
                Paint::Pattern(_, fg, _) => Some(fg),
                Paint::Nothing => None,
            };
            bars.push(Bar3 {
                lo: p0,
                hi: p1,
                paint,
                outline: bar_outline(rctx, s).filter(|o| o.width > 0.0),
                label: bar_data_label(c, c.kind, s, i),
                key: (sc.cam.depth(foot), sc.cam.depth(ctr)),
            });
        }
    }
    bars
}

/// Shade of a bar's top and bottom faces: the series colour times 0.75, as measured on
/// PowerPoint's default 3-D clustered column (perspective 30, rotX 15, rotY 20): fronts
/// (78,129,189), (193,80,76), (156,188,90) give tops (60,98,143), (145,60,58), (117,141,68).
/// The bottom face (seen only with a negative rotX) is assumed to match the top.
const BAR_TOP_SHADE: f64 = -0.25;

/// Shade of a bar's side faces: the series colour times 0.635, measured on the same chart:
/// fronts (78,129,189), (193,80,76), (156,188,90) give sides (50,82,121), (124,50,48),
/// (100,119,56).
const BAR_SIDE_SHADE: f64 = -0.365;

/// Draws the faces of bar `b` that face the camera; returns its data label and where it goes.
fn draw_box(ctx: &mut dyn Canvas, sc: &Scene<'_>, m: Affine, b: &Bar3<'_>) -> Option<(String, Point)> {
    let ([x0, y0, z0], [x1, y1, z1]) = (b.lo, b.hi);
    // Outward normal, corners and shade of each face.
    let faces: [(V3, [V3; 4], f64); 6] = [
        ([0.0, 0.0, -1.0], [[x0, y0, z0], [x1, y0, z0], [x1, y1, z0], [x0, y1, z0]], 0.0),
        ([0.0, 0.0, 1.0], [[x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1]], 0.0),
        ([0.0, 1.0, 0.0], [[x0, y1, z0], [x1, y1, z0], [x1, y1, z1], [x0, y1, z1]], BAR_TOP_SHADE),
        ([0.0, -1.0, 0.0], [[x0, y0, z0], [x1, y0, z0], [x1, y0, z1], [x0, y0, z1]], BAR_TOP_SHADE),
        ([1.0, 0.0, 0.0], [[x1, y0, z0], [x1, y1, z0], [x1, y1, z1], [x1, y0, z1]], BAR_SIDE_SHADE),
        ([-1.0, 0.0, 0.0], [[x0, y0, z0], [x0, y1, z0], [x0, y1, z1], [x0, y0, z1]], BAR_SIDE_SHADE),
    ];
    ctx.set_transform(m);
    for (_, pts, t) in faces.iter().filter(|(n, pts, _)| sc.cam.faces(*n, pts[0])) {
        let path = sc.poly(pts);
        if let Some(fc) = b.paint {
            ctx.set_paint(color(shade(fc, *t), 1.0));
            ctx.fill_path(&path);
        }
        if let Some(o) = b.outline {
            ctx.set_paint(color(o.col, 1.0));
            ctx.set_stroke(crate::chart::dashed_stroke(kurbo::Stroke::new(o.width), o.dash, &path));
            ctx.stroke_path(&path);
        }
    }
    let at = if sc.stacked {
        [(x0 + x1) / 2.0, (y0 + y1) / 2.0, z0]
    } else if sc.horiz {
        [x1, (y0 + y1) / 2.0, z0]
    } else {
        [(x0 + x1) / 2.0, y1, z0]
    };
    b.label.clone().map(|t| (t, sc.page(at)))
}

/// A 3-D surface chart (`c:surface3DChart`, §21.2.2.203): the grid's triangles cut into value
/// bands ([`crate::surface`]), the value as height, painted back to front; a wireframe strokes
/// the mesh in its bands' colours instead.
fn draw_surface(ctx: &mut dyn Canvas, rctx: &Ctx, sc: &Scene<'_>, m: Affine) {
    use crate::surface::{Gp, WIRE_WIDTH, bands, clip_band, grid_size, mesh_edges, split_segment, triangles, wireframe};
    let c = sc.c;
    let step = match sc.ticks.as_slice() {
        [a, b, ..] if b > a => b - a,
        _ => positive_span(sc.max - sc.min),
    };
    let bands = bands(rctx, c, (sc.min, sc.max, step));
    if bands.is_empty() {
        return;
    }
    let (ncat, ns) = grid_size(c);
    // Grid position to world: the surface spans the floor from wall to wall, the first category
    // and series on the front-left edges, the last ones on the back-right walls.
    let world = |p: &Gp| {
        let x = p[0] / ncat.saturating_sub(1).max(1) as f64 * sc.lc;
        let z = p[1] / ns.saturating_sub(1).max(1) as f64 * sc.depth;
        sc.wp(sc.cat_at(x), sc.val_at(p[2]), z)
    };
    let range = (sc.min, sc.max);
    ctx.set_transform(m);
    if wireframe(c) {
        let mut segs: Vec<(f64, usize, V3, V3)> = vec![];
        for (a, b) in mesh_edges(c, range) {
            for (k, p, q) in split_segment(&bands, a, b) {
                let (p, q) = (world(&p), world(&q));
                let mid = [0, 1, 2].map(|i| (p[i] + q[i]) / 2.0);
                segs.push((sc.cam.depth(mid), k, p, q));
            }
        }
        segs.sort_by(|a, b| b.0.total_cmp(&a.0));
        ctx.set_stroke(kurbo::Stroke::new(WIRE_WIDTH));
        for (_, k, p, q) in segs {
            let Some(band) = bands.get(k) else { continue };
            let mut path = BezPath::new();
            path.move_to(sc.page(p));
            path.line_to(sc.page(q));
            ctx.set_paint(color(band.line, 1.0));
            ctx.stroke_path(&path);
        }
        return;
    }
    let last = bands.len() - 1;
    let mut pieces: Vec<(f64, Rgba, Vec<V3>)> = vec![];
    for t in triangles(c, range) {
        for (k, band) in bands.iter().enumerate() {
            let Some(fill) = band.fill else { continue };
            let piece = clip_band(&t, (k > 0).then_some(band.lo), (k < last).then_some(band.hi));
            if piece.is_empty() {
                continue;
            }
            let pts: Vec<V3> = piece.iter().map(world).collect();
            let n = pts.len() as f64;
            let ctr = [0, 1, 2].map(|i| pts.iter().map(|p| p[i]).sum::<f64>() / n);
            pieces.push((sc.cam.depth(ctr), fill, pts));
        }
    }
    // Back to front.
    pieces.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (_, fill, pts) in &pieces {
        let path = sc.poly(pts);
        ctx.set_paint(color(*fill, 1.0));
        ctx.fill_path(&path);
        // A hairline in the same colour closes the seams between neighbouring pieces.
        ctx.set_stroke(kurbo::Stroke::new(0.5));
        ctx.stroke_path(&path);
    }
}

/// Whether `k` is an area chart, which this module draws as extruded areas.
pub(crate) fn is_area(k: ChartType) -> bool {
    matches!(k, ChartType::Area | ChartType::StackedArea | ChartType::PercentArea)
}

/// One series' area (one band of a stack) extruded in depth: its upper and lower edges as
/// (category, value) positions in world units, from the first point to the last, its depth span
/// and colour.
struct Slab {
    upper: Vec<(f64, f64)>,
    lower: Vec<(f64, f64)>,
    z0: f64,
    z1: f64,
    paint: Rgba,
    /// Painter's order: the depth of its row.
    key: f64,
}

/// Every series of an area chart as a slab in world units.
fn collect_slabs(rctx: &Ctx, sc: &Scene<'_>) -> Vec<Slab> {
    let c = sc.c;
    let ranges: Vec<Vec<Option<(f64, f64)>>> = (0..sc.ncat).map(|i| bar_ranges(sc, i)).collect();
    let mut slabs = vec![];
    for (si, s) in c.series.iter().enumerate() {
        let (mut upper, mut lower) = (vec![], vec![]);
        for (i, r) in ranges.iter().enumerate() {
            let Some((a, b)) = r.get(si).copied().flatten() else { continue };
            let x = sc.cat_at(i as f64 + 0.5);
            upper.push((x, sc.val_at(b)));
            lower.push((x, sc.val_at(a)));
        }
        if upper.len() < 2 {
            continue;
        }
        let row = if sc.rows > 1 { si } else { 0 };
        let z0 = row as f64 * sc.pitch + (sc.pitch - sc.bar_depth) / 2.0;
        let z1 = z0 + sc.bar_depth;
        let key = sc.cam.depth(sc.wp(sc.lc / 2.0, 0.0, (z0 + z1) / 2.0));
        slabs.push(Slab { upper, lower, z0, z1, paint: series_fill(rctx, c, si, Some(s)), key });
    }
    slabs
}

/// Draws the faces of `slab` that face the camera: the ones further back first, the front last.
fn draw_slab(ctx: &mut dyn Canvas, sc: &Scene<'_>, m: Affine, slab: &Slab) {
    let (z0, z1) = (slab.z0, slab.z1);
    let at = |(x, y): (f64, f64), z: f64| sc.wp(x, y, z);
    // A quad between edge points `a` and `b` running back in depth, with outward normal `n`.
    let quad = |a: (f64, f64), b: (f64, f64)| [at(a, z0), at(b, z0), at(b, z1), at(a, z1)];
    let normal = |a: (f64, f64), b: (f64, f64), up: f64| {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let s = if dx < 0.0 { -up } else { up };
        sc.wp(-dy * s, dx * s, 0.0)
    };
    let mut faces: Vec<(V3, [V3; 4], f64)> = vec![];
    for w in slab.upper.windows(2) {
        if let [a, b] = w {
            faces.push((normal(*a, *b, 1.0), quad(*a, *b), -0.2));
        }
    }
    for w in slab.lower.windows(2) {
        if let [a, b] = w {
            faces.push((normal(*a, *b, -1.0), quad(*a, *b), -0.35));
        }
    }
    if let (Some(&uf), Some(&lf), Some(&ul), Some(&ll)) = (slab.upper.first(), slab.lower.first(), slab.upper.last(), slab.lower.last()) {
        let out = if ul.0 >= uf.0 { 1.0 } else { -1.0 };
        faces.push((sc.wp(-out, 0.0, 0.0), quad(lf, uf), -0.35));
        faces.push((sc.wp(out, 0.0, 0.0), quad(ll, ul), -0.35));
    }
    let mut faces: Vec<(f64, [V3; 4], f64)> = faces
        .into_iter()
        .filter(|(n, pts, _)| sc.cam.faces(*n, pts[0]))
        .map(|(_, pts, t)| {
            let ctr = [0, 1, 2].map(|k| pts.iter().map(|p| p[k]).sum::<f64>() / 4.0);
            (sc.cam.depth(ctr), pts, t)
        })
        .collect();
    faces.sort_by(|a, b| b.0.total_cmp(&a.0));
    // The front (or, seen from behind, the back) outline: the upper edge, then the lower one back.
    let outline = |z: f64| -> Vec<V3> { slab.upper.iter().map(|p| at(*p, z)).chain(slab.lower.iter().rev().map(|p| at(*p, z))).collect() };
    ctx.set_transform(m);
    let back_seen = sc.cam.faces([0.0, 0.0, 1.0], sc.wp(0.0, 0.0, z1));
    if back_seen {
        ctx.set_paint(color(slab.paint, 1.0));
        ctx.fill_path(&sc.poly(&outline(z1)));
    }
    for (_, pts, t) in &faces {
        ctx.set_paint(color(shade(slab.paint, *t), 1.0));
        ctx.fill_path(&sc.poly(pts));
    }
    if !back_seen {
        ctx.set_paint(color(slab.paint, 1.0));
        ctx.fill_path(&sc.poly(&outline(z0)));
    }
}

/// The box's axis lines with outward tick marks: along the front floor edge (the category axis,
/// the value axis for bars), up the front-left edge (the value axis, the category axis for bars)
/// and, with depth rows, back along the right floor edge (the series axis). Each takes its axis'
/// own line, else PowerPoint's grey; a hidden value axis draws none.
fn draw_axes(ctx: &mut dyn Canvas, rctx: &Ctx, sc: &Scene<'_>, m: Affine) {
    let c = sc.c;
    let size = sc.size();
    let cat_line = chart_line(rctx, c.cat_axis_line.as_ref(), IMPLICIT_LINE);
    let val_line = chart_line(rctx, c.val_axis_line.as_ref(), IMPLICIT_LINE).filter(|_| !c.y_hidden);
    let cat_ticks: Vec<f64> = (0..=sc.ncat.min(1000)).map(|i| i as f64).collect();
    let val_ticks: Vec<f64> = sc.ticks.iter().map(|t| sc.val_at(*t)).collect();
    let (floor, floor_ticks, edge, edge_ticks) =
        if sc.horiz { (val_line, val_ticks, cat_line, cat_ticks) } else { (cat_line, cat_ticks, val_line, val_ticks) };
    // Each axis: its line (start, end), where along it its ticks fall, and their page direction.
    let mut axes: Vec<(Option<crate::chart::ChartPen<'_>>, V3, V3, Vec<V3>, (f64, f64))> = vec![
        (floor, [0.0; 3], [size[0], 0.0, 0.0], floor_ticks.iter().map(|&t| [t, 0.0, 0.0]).collect(), (0.0, 1.0)),
        (edge, [0.0; 3], [0.0, size[1], 0.0], edge_ticks.iter().map(|&t| [0.0, t, 0.0]).collect(), (-1.0, 0.0)),
    ];
    if sc.rows > 1 {
        let ticks = (0..=sc.rows).map(|k| [size[0], 0.0, k as f64 * sc.pitch]).collect();
        axes.push((Some(IMPLICIT_LINE.into()), [size[0], 0.0, 0.0], [size[0], 0.0, sc.depth], ticks, (1.0, 0.0)));
    }
    ctx.set_transform(m);
    for (line, a, b, ticks, (dx, dy)) in axes {
        let Some(crate::chart::ChartPen { col, width, dash }) = line else { continue };
        let mut path = BezPath::new();
        path.move_to(sc.page(a));
        path.line_to(sc.page(b));
        for t in ticks {
            let p = sc.page(t);
            path.move_to(p);
            path.line_to((p.x + dx * IMPLICIT_TICK, p.y + dy * IMPLICIT_TICK));
        }
        ctx.set_paint(color(col, 1.0));
        ctx.set_stroke(crate::chart::dashed_stroke(kurbo::Stroke::new(width), dash, &path));
        ctx.stroke_path(&path);
    }
}

/// Value labels up the front edge of the side wall (along the front of the floor for bars),
/// category labels along the front of the floor (of the side wall for bars) and, with depth rows,
/// series labels on the right.
fn draw_axis_labels(ctx: &mut dyn Canvas, rctx: &Ctx, sc: &Scene<'_>, m: Affine, base: f64, text_col: Rgba) {
    let style = |align, anchor| LabelStyle { size: base, align, anchor, col: text_col, bold: false };
    // A label right-aligned left of `p`, or centred below it.
    let off = IMPLICIT_TICK + base * 0.3;
    // Labels left of the front edge, below the floor and right of the series axis stand further
    // off than 2-D labels (see the `*_LABEL_EXTRA_EM` constants).
    let (edge_off, floor_off, series_off) = (off + base * EDGE_LABEL_EXTRA_EM, off + base * FLOOR_LABEL_EXTRA_EM, off + base * SERIES_LABEL_EXTRA_EM);
    let left_of = |p: Point| Rect::new(p.x - sc.left - (edge_off - off), p.y - base, p.x - edge_off, p.y + base);
    let below = |p: Point, half: f64| Rect::new(p.x - half, p.y + floor_off, p.x + half, p.y + floor_off + base * 1.3);
    if !sc.c.y_hidden {
        for &t in &sc.ticks {
            let p = sc.page(sc.wp(0.0, sc.val_at(t), 0.0));
            let text = sc.c.axis_label(false, t);
            let (r, st) =
                if sc.horiz { (below(p, base * 4.0), style(Align::Center, Anchor::Top)) } else { (left_of(p), style(Align::Right, Anchor::Middle)) };
            label(ctx, rctx, m, &text, r, st);
        }
    }
    let size = sc.size();
    let half = (sc.page([size[0], 0.0, 0.0]).x - sc.page([0.0; 3]).x).abs() / sc.lc / 2.0;
    let half = half.max(base);
    for i in 0..sc.ncat.min(1000) {
        let name = sc.cat_name(i);
        if name.is_empty() || sc.c.x_hidden {
            continue;
        }
        // A surface's categories lie on the grid from wall to wall.
        let x = if sc.c.kind == ChartType::Surface && sc.ncat > 1 { i as f64 * sc.lc / (sc.ncat - 1) as f64 } else { i as f64 + 0.5 };
        let p = sc.page(sc.wp(sc.cat_at(x), 0.0, 0.0));
        let (r, st) = if sc.horiz { (left_of(p), style(Align::Right, Anchor::Middle)) } else { (below(p, half), style(Align::Center, Anchor::Top)) };
        label(ctx, rctx, m, &name, r, st);
    }
    if sc.rows > 1 && !sc.c.series_axis_hidden {
        for (si, sr) in sc.c.series.iter().enumerate() {
            // A surface's rows lie on the grid from the front edge to the back wall.
            let z = if sc.c.kind == ChartType::Surface { si as f64 * sc.depth / (sc.rows - 1) as f64 } else { si as f64 * sc.pitch + sc.pitch / 2.0 };
            let p = sc.page([size[0], 0.0, z]);
            let r = Rect::new(p.x + series_off, p.y - base, p.x + sc.right + base + (series_off - off), p.y + base);
            label(ctx, rctx, m, &sr.name, r, style(Align::Left, Anchor::Middle));
        }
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
