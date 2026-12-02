//! Surface charts (ECMA-376 Part 1 §21.2.2.204 `c:surfaceChart`, §21.2.2.203 `c:surface3DChart`):
//! the values form a grid, categories across and series going back (series 0 at the bottom of a
//! contour chart, in the front row of a 3-D one). The value axis is cut into bands at its major
//! unit (§21.2.2.13 `c:bandFmt`: band 0 is the lowest); every grid cell is split into two
//! triangles and each triangle is cut along the band limits, so each band is an exact region
//! of the interpolated surface.
//!
//! This module lays out and draws the contour (2-D) chart and gives the 3-D chart
//! ([`crate::chart3d`]) its bands and pieces.

use crate::canvas::Canvas;
use crate::chart::{IMPLICIT_LINE, LabelStyle, chart_line, label, positive_span, series_color};
use crate::color;
use deckcraft_color::Rgba;
use deckcraft_model::chart::Chart;
use deckcraft_model::resolve::Ctx;
use deckcraft_model::style::Fill;
use deckcraft_model::text::{Align, Anchor};
use kurbo::{Affine, BezPath, Point, Rect, Shape};

/// A grid point: category position, series position, value.
pub(crate) type Gp = [f64; 3];

/// The most bands drawn (the rest of the range joins the last one).
const MAX_BANDS: usize = 255;
/// The most grid points drawn (categories times series).
const MAX_CELLS: usize = 200_000;
/// The width of a wireframe's lines, in points.
pub(crate) const WIRE_WIDTH: f64 = 0.75;

/// One value band: its range, its fill (`None`: unfilled) and its line colour.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Band {
    pub(crate) lo: f64,
    pub(crate) hi: f64,
    pub(crate) fill: Option<Rgba>,
    pub(crate) line: Rgba,
}

/// Whether the chart draws only lines (`c:wireframe`).
pub(crate) fn wireframe(c: &Chart) -> bool {
    c.surface.as_ref().is_some_and(|s| s.wireframe)
}

/// The value axis scale (min, max, major unit) the bands are cut from: the file's limits and
/// major unit, else the automatic ones.
pub(crate) fn value_scale(c: &Chart) -> (f64, f64, f64) {
    let (lo, hi, step) = c.axis_scale(false, 8).unwrap_or((0.0, 1.0, 1.0));
    let (lo, hi) = if lo.is_finite() && hi.is_finite() && hi > lo { (lo, hi) } else { (0.0, 1.0) };
    let step = if step.is_finite() && step > 0.0 { step } else { hi - lo };
    (lo, hi, step)
}

/// The bands of scale `(min, max, step)`, lowest first, with their formats.
pub(crate) fn bands(rctx: &Ctx, c: &Chart, (min, max, step): (f64, f64, f64)) -> Vec<Band> {
    let span = positive_span(max - min);
    let n = ((span / step.max(span / MAX_BANDS as f64)) - 1e-9).ceil().clamp(1.0, MAX_BANDS as f64) as usize;
    let formats = c.surface.as_ref().map(|s| s.bands.as_slice()).unwrap_or_default();
    (0..n)
        .map(|i| {
            let lo = min + i as f64 * step;
            let hi = if i + 1 == n { max } else { (min + (i + 1) as f64 * step).min(max) };
            let auto = series_color(rctx, c, i);
            let f = formats.iter().find(|b| b.idx as usize == i);
            let fill = match f.and_then(|b| b.fill.as_ref()) {
                Some(Fill::None) => None,
                Some(Fill::Solid { color: cc }) => Some(rctx.color(cc, None)),
                Some(Fill::Pattern(p)) => Some(rctx.color(&p.fg, None)),
                _ => Some(auto),
            };
            let line = match f.and_then(|b| b.line.as_ref()).and_then(|l| l.fill.as_ref()) {
                Some(Fill::Solid { color: cc }) => rctx.color(cc, None),
                _ => fill.unwrap_or(auto),
            };
            Band { lo, hi, fill, line }
        })
        .collect()
}

/// The legend's entries: each band's range ("lo-hi" in the value axis' number format), its
/// key's fill and line, lowest band first.
pub(crate) fn legend_bands(rctx: &Ctx, c: &Chart) -> Vec<(String, Option<Rgba>, Rgba)> {
    bands(rctx, c, value_scale(c))
        .into_iter()
        .map(|b| {
            let name = format!("{}-{}", c.axis_label(false, b.lo), c.axis_label(false, b.hi));
            let fill = if wireframe(c) { None } else { b.fill };
            (name, fill, b.line)
        })
        .collect()
}

/// The grid's size: categories across and series back, each at least 1.
pub(crate) fn grid_size(c: &Chart) -> (usize, usize) {
    let ncat = c.categories.len().max(c.series.iter().map(|s| s.values.len()).max().unwrap_or(0)).max(1);
    let ns = c.series.len().max(1);
    if ncat.saturating_mul(ns) > MAX_CELLS { (ncat.min(MAX_CELLS / ns.min(MAX_CELLS)).max(1), ns.min(MAX_CELLS)) } else { (ncat, ns) }
}

/// The value at category `i` of series `j`, clamped to the scale; `None` when missing.
fn value(c: &Chart, i: usize, j: usize, (min, max): (f64, f64)) -> Option<f64> {
    c.series.get(j)?.values.get(i).copied().flatten().filter(|v| v.is_finite()).map(|v| v.clamp(min, max))
}

/// The grid's triangles (two per cell of four known values), in grid positions: category
/// index across, series index back. A grid one point wide (or deep) is drawn as a strip one
/// unit wide (deep) by repeating its points.
pub(crate) fn triangles(c: &Chart, range: (f64, f64)) -> Vec<[Gp; 3]> {
    let (ncat, ns) = grid_size(c);
    let at = |i: usize, j: usize| -> Option<Gp> {
        let (si, sj) = (i.min(ncat - 1), j.min(ns - 1));
        value(c, si, sj, range).map(|v| [i as f64, j as f64, v])
    };
    let (cols, rows) = (ncat.max(2), ns.max(2));
    let mut out = Vec::new();
    for j in 0..rows - 1 {
        for i in 0..cols - 1 {
            let (Some(a), Some(b), Some(d), Some(e)) = (at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)) else { continue };
            out.push([a, b, d]);
            out.push([a, d, e]);
        }
    }
    out
}

/// The edges of the grid (along the categories and along the series) between known values.
pub(crate) fn mesh_edges(c: &Chart, range: (f64, f64)) -> Vec<(Gp, Gp)> {
    let (ncat, ns) = grid_size(c);
    let at = |i: usize, j: usize| value(c, i.min(ncat - 1), j.min(ns - 1), range).map(|v| [i as f64, j as f64, v]);
    let (cols, rows) = (ncat.max(2), ns.max(2));
    let mut out = Vec::new();
    for j in 0..rows {
        for i in 0..cols {
            let Some(a) = at(i, j) else { continue };
            if i + 1 < cols
                && let Some(b) = at(i + 1, j)
            {
                out.push((a, b));
            }
            if j + 1 < rows
                && let Some(b) = at(i, j + 1)
            {
                out.push((a, b));
            }
        }
    }
    out
}

fn lerp(a: Gp, b: Gp, level: f64) -> Gp {
    let t = if (b[2] - a[2]).abs() > 1e-300 { ((level - a[2]) / (b[2] - a[2])).clamp(0.0, 1.0) } else { 0.0 };
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, level]
}

/// `poly` cut to the side of `level` where the value is at least it (`above`) or at most it.
fn clip_level(poly: &[Gp], level: f64, above: bool) -> Vec<Gp> {
    let inside = |p: &Gp| if above { p[2] >= level } else { p[2] <= level };
    let mut out = Vec::with_capacity(poly.len() + 2);
    for (k, &a) in poly.iter().enumerate() {
        let Some(&b) = poly.get((k + 1) % poly.len()) else { continue };
        match (inside(&a), inside(&b)) {
            (true, true) => out.push(b),
            (true, false) => out.push(lerp(a, b, level)),
            (false, true) => {
                out.push(lerp(a, b, level));
                out.push(b);
            }
            (false, false) => {}
        }
    }
    out
}

/// The part of `poly` whose values lie in `lo..=hi` (`None` for no limit), with the values at
/// its new corners linearly interpolated along the edges; empty when nothing is left.
pub(crate) fn clip_band(poly: &[Gp], lo: Option<f64>, hi: Option<f64>) -> Vec<Gp> {
    let mut p = poly.to_vec();
    if let Some(lo) = lo {
        p = clip_level(&p, lo, true);
    }
    if let Some(hi) = hi
        && p.len() >= 3
    {
        p = clip_level(&p, hi, false);
    }
    if p.len() >= 3 { p } else { Vec::new() }
}

/// Segment `a`–`b` cut at the band limits: each piece with its band.
pub(crate) fn split_segment(bands: &[Band], a: Gp, b: Gp) -> Vec<(usize, Gp, Gp)> {
    let (lo, hi) = if a[2] <= b[2] { (a, b) } else { (b, a) };
    let mut out = vec![];
    let mut from = lo;
    for (k, band) in bands.iter().enumerate() {
        if k + 1 == bands.len() || band.hi >= hi[2] {
            out.push((k, from, hi));
            break;
        }
        if band.hi > from[2] {
            let to = lerp(lo, hi, band.hi);
            out.push((k, from, to));
            from = to;
        }
    }
    out
}

/// The segment of triangle `t` where its value equals `level`, if it crosses it.
fn level_segment(t: &[Gp; 3], level: f64) -> Option<(Gp, Gp)> {
    let mut pts = vec![];
    for k in 0..3 {
        let (a, b) = (t[k], t[(k + 1) % 3]);
        if (a[2] < level) != (b[2] < level) {
            pts.push(lerp(a, b, level));
        }
    }
    match pts.as_slice() {
        [p, q] => Some((*p, *q)),
        _ => None,
    }
}

fn path_of(pts: &[Point]) -> BezPath {
    let mut p = BezPath::new();
    for (k, q) in pts.iter().enumerate() {
        if k == 0 { p.move_to(*q) } else { p.line_to(*q) }
    }
    p.close_path();
    p
}

/// Draws a contour chart (`c:surfaceChart`, seen from the top) into `area`: series names down
/// the left (the series axis), category names along the bottom, no value axis.
pub(crate) fn draw_contour(ctx: &mut dyn Canvas, rctx: &Ctx, c: &Chart, m: Affine, area: Rect, base: f64, text_col: Rgba) {
    let (ncat, ns) = grid_size(c);
    let text_w = |s: &str| s.chars().count() as f64 * base * 0.55;
    let pad = base * 0.5;
    let gap = crate::chart::IMPLICIT_TICK + base * 0.3;
    let left = if c.series_axis_hidden { 0.0 } else { c.series.iter().take(ns).map(|s| text_w(&s.name)).fold(0.0, f64::max) + gap };
    let left = left.min(area.width() * 0.4);
    let below = if c.x_hidden { 0.0 } else { gap + base * 1.3 };
    let plot = Rect::new(area.x0 + pad + left, area.y0 + pad, area.x1 - pad, area.y1 - pad - below);
    if plot.width() <= 1.0 || plot.height() <= 1.0 {
        return;
    }
    if let Some(f) = &c.plot_fill {
        crate::paint::fill_path(ctx, rctx, f, None, &plot.to_path(0.1), plot, m, deckcraft_geom::preset::FillMode::Norm, 1.0, rctx.pres);
    }
    let (min, max, step) = value_scale(c);
    let bands = bands(rctx, c, (min, max, step));
    let (cols, rows) = (ncat.max(2), ns.max(2));
    let to_page = |p: &Gp| {
        let t = p[0] / (cols - 1) as f64;
        let t = if c.cat_reversed { 1.0 - t } else { t };
        Point::new(plot.x0 + t * plot.width(), plot.y1 - p[1] / (rows - 1) as f64 * plot.height())
    };
    let tris = triangles(c, (min, max));
    ctx.set_transform(m);
    if wireframe(c) {
        let mut paths: Vec<BezPath> = vec![BezPath::new(); bands.len()];
        for t in &tris {
            for (k, b) in bands.iter().enumerate().skip(1) {
                if let (Some((p, q)), Some(path)) = (level_segment(t, b.lo), paths.get_mut(k)) {
                    path.move_to(to_page(&p));
                    path.line_to(to_page(&q));
                }
            }
        }
        for (b, path) in bands.iter().zip(&paths) {
            if !path.elements().is_empty() {
                ctx.set_paint(color(b.line, 1.0));
                ctx.set_stroke(kurbo::Stroke::new(WIRE_WIDTH));
                ctx.stroke_path(path);
            }
        }
    } else {
        // Each band is drawn over everything at or above its lower limit, lowest first, so
        // neighbouring bands meet without seams.
        for (k, b) in bands.iter().enumerate() {
            let Some(col) = b.fill else { continue };
            let lo = (k > 0).then_some(b.lo);
            let mut path = BezPath::new();
            for t in &tris {
                let piece = clip_band(t, lo, None);
                if piece.is_empty() {
                    continue;
                }
                let mut pts: Vec<Point> = piece.iter().map(to_page).collect();
                // One winding for every piece, so shared edges cancel in one fill.
                if signed_area(&pts) < 0.0 {
                    pts.reverse();
                }
                path.extend(path_of(&pts));
            }
            if !path.elements().is_empty() {
                ctx.set_paint(color(col, 1.0));
                ctx.fill_path(&path);
            }
        }
    }
    // The plot's frame: the category axis line along the bottom, the series axis up the left.
    if let Some(crate::chart::ChartPen { col, width, dash }) = chart_line(rctx, c.cat_axis_line.as_ref(), IMPLICIT_LINE) {
        let mut ax = BezPath::new();
        ax.move_to((plot.x0, plot.y0));
        ax.line_to((plot.x0, plot.y1));
        ax.line_to((plot.x1, plot.y1));
        ctx.set_transform(m);
        ctx.set_paint(color(col, 1.0));
        ctx.set_stroke(crate::chart::dashed_stroke(kurbo::Stroke::new(width), dash, &ax));
        ctx.stroke_path(&ax);
    }
    let style = |align, anchor| LabelStyle { size: base, align, anchor, col: text_col, bold: false };
    if !c.x_hidden {
        let half = (plot.width() / cols as f64).max(base * 2.0);
        for i in 0..ncat.min(1000) {
            let name = if i < c.categories.len() { c.category_label(i) } else { (i + 1).to_string() };
            if name.is_empty() {
                continue;
            }
            let gx = if ncat == 1 { 0.5 } else { i as f64 };
            let p = to_page(&[gx, 0.0, 0.0]);
            label(
                ctx,
                rctx,
                m,
                &name,
                Rect::new(p.x - half, plot.y1 + gap, p.x + half, plot.y1 + gap + base * 1.3),
                style(Align::Center, Anchor::Top),
            );
        }
    }
    if !c.series_axis_hidden {
        for (j, s) in c.series.iter().take(ns.min(1000)).enumerate() {
            let gy = if ns == 1 { 0.5 } else { j as f64 };
            let p = to_page(&[0.0, gy, 0.0]);
            let r = Rect::new(area.x0, p.y - base, plot.x0 - gap, p.y + base);
            label(ctx, rctx, m, &s.name, r, style(Align::Right, Anchor::Middle));
        }
    }
}

/// Twice the signed area of polygon `pts` (positive: counter-clockwise in y-down page space
/// reads clockwise).
pub(crate) fn signed_area(pts: &[Point]) -> f64 {
    let n = pts.len();
    (0..n)
        .map(|k| {
            let (a, b) = (pts[k], pts[(k + 1) % n]);
            a.x * b.y - b.x * a.y
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bands3() -> Vec<Band> {
        let b = |lo, hi| Band { lo, hi, fill: None, line: Rgba::rgb(0, 0, 0) };
        vec![b(0.0, 1.0), b(1.0, 2.0), b(2.0, 3.0)]
    }

    fn area(p: &[Gp]) -> f64 {
        let n = p.len();
        (0..n).map(|k| p[k][0] * p[(k + 1) % n][1] - p[(k + 1) % n][0] * p[k][1]).sum::<f64>().abs() / 2.0
    }

    #[test]
    fn a_triangle_cut_into_bands_keeps_its_whole_area() {
        let t = [[0.0, 0.0, 0.2], [1.0, 0.0, 2.7], [0.0, 1.0, 1.4]];
        let bands = bands3();
        let pieces: Vec<Vec<Gp>> =
            bands.iter().enumerate().map(|(k, b)| clip_band(&t, (k > 0).then_some(b.lo), (k + 1 < bands.len()).then_some(b.hi))).collect();
        let total: f64 = pieces.iter().map(|p| area(p)).sum();
        assert!((total - area(&t)).abs() < 1e-9, "{total}");
        assert!(pieces.iter().all(|p| !p.is_empty()), "the triangle spans all three bands");
        for (p, b) in pieces.iter().zip(&bands) {
            assert!(p.iter().all(|q| q[2] >= b.lo - 1e-9 && q[2] <= b.hi + 1e-9), "{p:?} inside {b:?}");
        }
    }

    #[test]
    fn a_segment_splits_at_every_band_it_crosses() {
        let parts = split_segment(&bands3(), [0.0, 0.0, 2.5], [1.0, 0.0, 0.5]);
        assert_eq!(parts.iter().map(|p| p.0).collect::<Vec<_>>(), vec![0, 1, 2]);
        let len: f64 = parts.iter().map(|(_, a, b)| (b[0] - a[0]).abs()).sum();
        assert!((len - 1.0).abs() < 1e-9);
    }

    #[test]
    fn a_missing_value_leaves_its_cells_out() {
        let mut c = Chart::sample(deckcraft_model::chart::ChartType::Surface);
        let full = triangles(&c, (0.0, 10.0)).len();
        c.series[1].values[1] = None;
        let holed = triangles(&c, (0.0, 10.0)).len();
        assert!(holed < full, "{holed} < {full}");
    }

    fn contour(c: Chart) -> crate::Image {
        use deckcraft_model::{Presentation, Shape, ShapeId, ShapeKind, Xfrm};
        let mut p = Presentation::default();
        let sh =
            Shape { id: ShapeId(900), xfrm: Some(Xfrm::new(100.0, 100.0, 600.0, 300.0)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() };
        std::sync::Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
        crate::render_slide(&p, 0, &crate::RenderOpts { scale: 1.0, ..Default::default() })
    }

    fn surface_chart() -> Chart {
        let mut c = Chart::sample(deckcraft_model::chart::ChartType::Surface);
        c.title = None;
        c.legend = None;
        c
    }

    /// Samples over the middle of the plot (as the acceptance test's grid).
    fn samples(img: &crate::Image) -> Vec<[u8; 4]> {
        (0..7).flat_map(|i| (0..5).map(move |j| (280 + i * 40, 180 + j * 30))).map(|(x, y)| img.pixel(x, y)).collect()
    }

    #[test]
    fn a_band_with_its_own_fill_is_drawn_in_it() {
        use deckcraft_model::chart::{BandFormat, SurfaceStyle};
        use deckcraft_model::style::ColorRef;
        let red = |px: &[u8; 4]| px[0] > 200 && px[1] < 40 && px[2] < 40;
        let plain = contour(surface_chart());
        assert!(!samples(&plain).iter().any(red), "no automatic band is pure red");
        let mut c = surface_chart();
        let (min, max, step) = value_scale(&c);
        let n = ((max - min) / step).round() as u32;
        let bands = (0..n).map(|idx| BandFormat { idx, fill: Some(Fill::solid(ColorRef::rgb(Rgba::rgb(255, 0, 0)))), line: None }).collect();
        c.surface = Some(SurfaceStyle { wireframe: false, bands });
        let img = contour(c);
        let reds = samples(&img).iter().filter(|p| red(p)).count();
        assert!(reds >= 30, "only {reds} of 35 samples take the bands' own red fill");
    }

    #[test]
    fn a_wireframe_contour_strokes_band_limits_without_filling() {
        use deckcraft_model::chart::SurfaceStyle;
        let white = |px: &[u8; 4]| px[0] > 245 && px[1] > 245 && px[2] > 245;
        let filled = samples(&contour(surface_chart())).iter().filter(|p| white(p)).count();
        let mut c = surface_chart();
        c.surface = Some(SurfaceStyle { wireframe: true, bands: vec![] });
        let img = contour(c);
        let wire = samples(&img).iter().filter(|p| white(p)).count();
        assert!(wire > filled + 20, "wireframe leaves the plot open: {wire} white samples vs {filled} filled");
        // Its lines are drawn somewhere in the plot.
        let inked = (200..700).step_by(2).flat_map(|x| (110..360).step_by(2).map(move |y| (x, y))).any(|(x, y)| !white(&img.pixel(x, y)));
        assert!(inked, "no band limit drawn");
    }

    #[test]
    fn the_legend_lists_the_bands_lowest_first() {
        let c = surface_chart();
        let p = deckcraft_model::Presentation::default();
        let rctx = Ctx::for_slide(&p, &p.slides[0]).expect("ctx");
        let entries = legend_bands(&rctx, &c);
        assert!(entries.len() >= 2, "{entries:?}");
        let lows: Vec<f64> = entries.iter().filter_map(|(n, _, _)| n.split('-').next()?.parse().ok()).collect();
        assert_eq!(lows.len(), entries.len(), "every entry reads lo-hi: {entries:?}");
        assert!(lows.windows(2).all(|w| w[0] < w[1]), "lowest first: {lows:?}");
        assert!(entries.iter().all(|(_, fill, _)| fill.is_some()), "filled bands have filled keys");
    }
}
