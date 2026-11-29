//! Drawing laid-out text through a WordArt warp ([`deckcraft_geom::warp`]).
//!
//! Glyph outlines are placed in layout space, flattened, cut into short segments and every point
//! is mapped through the warp, so straight glyph edges bend with the guides. Underlines and
//! highlights are warped the same way.

use deckcraft_geom::warp::{Warp, WarpLine};
use deckcraft_text::{GlyphRun, TextLayout};
use kurbo::{Affine, BezPath, PathEl, Point, Rect, Shape as _};
use vello_cpu::peniko;

use crate::canvas::Canvas;

use crate::canvas::Paint;
use crate::text_draw::{LineIndex, line_bounds, text_gradient};
use crate::{ParaState, TextStates, color, glyph, scale_of, text_transform};

/// Most points one warped glyph may have (a hostile size or zoom can't explode the work).
const MAX_POINTS: usize = 40_000;

/// The line of `l` a glyph of paragraph `para` on baseline `y` belongs to, by scanning.
pub(crate) fn line_of_scan(l: &TextLayout, para: usize, y: f64) -> Option<usize> {
    if let Some(&(first, count)) = l.para_lines.get(para) {
        if count == 0 {
            return None;
        }
        let end = (first + count).min(l.lines.len());
        if first < end {
            let mut best: Option<(usize, f64)> = None;
            for (rel_i, li) in l.lines[first..end].iter().enumerate() {
                let inside = y >= li.top - 0.01 && y <= li.bottom + 0.01;
                let d = if inside { 0.0 } else { (li.baseline - y).abs() };
                if best.is_none_or(|(_, bd)| d < bd) {
                    best = Some((first + rel_i, d));
                }
            }
            return best.map(|(i, _)| i);
        }
    }
    let mut best: Option<(usize, f64)> = None;
    for (i, li) in l.lines.iter().enumerate().filter(|(_, li)| li.para == para) {
        let inside = y >= li.top - 0.01 && y <= li.bottom + 0.01;
        let d = if inside { 0.0 } else { (li.baseline - y).abs() };
        if best.is_none_or(|(_, bd)| d < bd) {
            best = Some((i, d));
        }
    }
    best.map(|(i, _)| i)
}

/// Where a line meets a follow guide, above its baseline: 3/8 of the way up the font's
/// ascent + descent box (measured on Arial, Times New Roman and Courier New in PowerPoint).
fn ref_offset(run: &GlyphRun) -> f64 {
    let f = &run.face;
    let k = run.size / f.upem.max(1.0);
    ((0.375 * (f.ascent + f.descent) - f.descent) * k).clamp(-run.size, run.size)
}

/// `path` flattened with tolerance `tol`, cut into pieces of at most `seg` and mapped by `f`.
pub(crate) fn warp_path(path: &BezPath, tol: f64, seg: f64, f: &dyn Fn(Point) -> Point) -> BezPath {
    let mut out = BezPath::new();
    let mut last: Option<Point> = None;
    let mut start: Option<Point> = None;
    let mut budget = MAX_POINTS;
    let segment = |out: &mut BezPath, a: Point, b: Point, budget: &mut usize| {
        let n = ((b - a).hypot() / seg).ceil();
        let n = if n.is_finite() { (n as usize).clamp(1, 512) } else { 1 };
        for i in 1..=n {
            if *budget == 0 {
                return;
            }
            *budget -= 1;
            out.line_to(f(a.lerp(b, i as f64 / n as f64)));
        }
    };
    kurbo::flatten(path.iter(), tol, |el| match el {
        PathEl::MoveTo(p) => {
            if let (Some(a), Some(s)) = (last, start)
                && (a - s).hypot() > 1e-9
            {
                segment(&mut out, a, s, &mut budget);
            }
            out.move_to(f(p));
            last = Some(p);
            start = Some(p);
        }
        PathEl::LineTo(p) => {
            if let Some(a) = last {
                segment(&mut out, a, p, &mut budget);
            }
            last = Some(p);
        }
        PathEl::ClosePath => {
            if let (Some(a), Some(s)) = (last, start) {
                segment(&mut out, a, s, &mut budget);
            }
            out.close_path();
            last = start;
        }
        _ => {}
    });
    out
}

/// `paint` (laid out in unwarped space) carried through the warp `f` around the glyph whose
/// unwarped box is `b`: the warp is replaced by its first-order (affine) approximation at the
/// glyph's centre, so every point of the warped glyph takes about the colour of its unwarped
/// position. Solid and tiled paints are returned as they are.
fn warp_paint(paint: Paint, b: Rect, f: &dyn Fn(Point) -> Point) -> Paint {
    let c = b.center();
    let h = (b.width().max(b.height()) * 0.25).max(1e-3);
    let (px, nx) = (f(Point::new(c.x + h, c.y)), f(Point::new(c.x - h, c.y)));
    let (py, ny) = (f(Point::new(c.x, c.y + h)), f(Point::new(c.x, c.y - h)));
    let (jxx, jyx) = ((px.x - nx.x) / (2.0 * h), (px.y - nx.y) / (2.0 * h));
    let (jxy, jyy) = ((py.x - ny.x) / (2.0 * h), (py.y - ny.y) / (2.0 * h));
    let det = jxx * jyy - jxy * jyx;
    let wc = f(c);
    if !(det.is_finite() && det.abs() > 1e-9 && wc.x.is_finite() && wc.y.is_finite()) {
        return paint;
    }
    // The local affine map: p ↦ wc + J (p − c).
    let lin = |p: Point| {
        let (dx, dy) = (p.x - c.x, p.y - c.y);
        Point::new(wc.x + jxx * dx + jxy * dy, wc.y + jyx * dx + jyy * dy)
    };
    match paint {
        Paint::Linear { start, end, stops } => {
            // t(p) = (p − start)·g with g = d / |d|²; in warped space t(q) = t(c) + g'·(q − wc)
            // with g' = J⁻ᵀ g.
            let (dx, dy) = (end.x - start.x, end.y - start.y);
            let d2 = dx * dx + dy * dy;
            if !(d2.is_finite() && d2 > 1e-18) {
                return Paint::Linear { start, end, stops };
            }
            let (gx, gy) = (dx / d2, dy / d2);
            let tc = (c.x - start.x) * gx + (c.y - start.y) * gy;
            let (wx, wy) = ((jyy * gx - jyx * gy) / det, (-jxy * gx + jxx * gy) / det);
            let w2 = wx * wx + wy * wy;
            let (sx, sy) = (wx / w2, wy / w2);
            let s = Point::new(wc.x - tc * sx, wc.y - tc * sy);
            let e = Point::new(s.x + sx, s.y + sy);
            if !(w2 > 1e-18 && s.x.is_finite() && s.y.is_finite() && e.x.is_finite() && e.y.is_finite()) {
                return Paint::Linear { start: lin(start), end: lin(end), stops };
            }
            Paint::Linear { start: s, end: e, stops }
        }
        Paint::Radial { focus, center, radius, stops } => {
            Paint::Radial { focus: lin(focus), center: lin(center), radius: radius * det.abs().sqrt(), stops }
        }
        other => other,
    }
}

struct Item<'a> {
    run: &'a GlyphRun,
    path: BezPath,
    line: usize,
    state: ParaState,
}

/// Draw `l` (laid out in text rect `tr`, shape transform `m`) through `warp`.
pub(crate) fn draw(ctx: &mut dyn Canvas, l: &TextLayout, tr: Rect, m: Affine, states: TextStates, warp: &Warp) {
    draw_with(ctx, l, tr, m, states, Some(warp), None);
}

/// Draw `l` (laid out in text rect `tr`, shape transform `m`) through `warp`, if any, then seen
/// through a legacy perspective camera, if any: the extrusion sides of every glyph first, then
/// the glyphs' projected faces.
pub(crate) fn draw_with(
    ctx: &mut dyn Canvas,
    l: &TextLayout,
    tr: Rect,
    m: Affine,
    states: TextStates,
    warp: Option<&Warp>,
    persp: Option<&crate::legacy3d::TextPerspective>,
) {
    let para = |i: usize| states.para(i);
    let m = text_transform(m, tr, l.rotation);
    let n = l.lines.len();
    let lines_of = LineIndex::new(l);
    let mut ink: Vec<Option<Rect>> = vec![None; n];
    let mut off: Vec<Option<f64>> = vec![None; n];
    let mut items: Vec<Item> = Vec::new();
    for run in &l.runs {
        let k = run.size / run.face.upem.max(1.0);
        let skew = if run.fake_italic { Affine::new([1.0, 0.0, -0.2, 1.0, 0.0, 0.0]) } else { Affine::IDENTITY };
        for (gi, (gid, x, y)) in run.glyphs.iter().enumerate() {
            let Some(li) = lines_of.line_of(run.para, *y) else { continue };
            if let Some(o) = off.get_mut(li) {
                *o = Some(o.map_or(ref_offset(run), |v| v.max(ref_offset(run))));
            }
            let outline = glyph(&run.face, *gid);
            if outline.elements().is_empty() {
                continue;
            }
            let mut path = (*outline).clone();
            path.apply_affine(Affine::translate((*x, *y)) * skew * Affine::scale(k));
            let b = path.bounding_box();
            if !(b.x0.is_finite() && b.y0.is_finite() && b.x1.is_finite() && b.y1.is_finite()) {
                continue;
            }
            if let Some(slot) = ink.get_mut(li) {
                *slot = Some(slot.map_or(b, |r| r.union(b)));
            }
            items.push(Item { run, path, line: li, state: states.glyph(run, gi) });
        }
    }
    let lines: Vec<WarpLine> = l
        .lines
        .iter()
        .enumerate()
        .map(|(i, li)| {
            let o = off.get(i).copied().flatten().unwrap_or(0.18 * (li.bottom - li.top));
            WarpLine { ink: ink.get(i).copied().flatten(), extent: li.extent, ref_y: li.baseline - o }
        })
        .collect();
    let mapper = warp.map(|w| w.mapper(&lines, l.inner));
    // The warp alone (the extrusion is swept from this outline) and the warp seen in perspective.
    let flat = |li: usize, p: Point| mapper.as_ref().map_or(p, |mp| mp.map(li, p));
    let map = |li: usize, p: Point| {
        let q = flat(li, p);
        persp.map_or(q, |t| t.frame.map(q))
    };
    let px = scale_of(m).max(1e-6) * mapper.as_ref().map_or(1.0, |mp| mp.zoom());
    let tol = (0.1 / px).clamp(1e-4, 2.0);
    let seg = (2.0 / px).clamp(1e-3, 50.0);
    let deco = |ctx: &mut dyn Canvas, d: &deckcraft_text::Deco| {
        let ps = para(d.para);
        if !ps.visible || ps.opacity <= 0.001 {
            return;
        }
        let y = (d.rect.y0 + d.rect.y1) / 2.0;
        let Some(li) = lines_of.line_of(d.para, y) else { return };
        ctx.set_transform(m * Affine::translate(ps.offset));
        ctx.set_paint(color(d.color, ps.opacity));
        if let Some(tri) = crate::text_draw::shape_path(d) {
            ctx.fill_path(&warp_path(&tri, tol, seg, &|p| map(li, p)));
        }
        for r in d.pieces() {
            let path = warp_path(&r.to_path(0.1), tol, seg, &|p| map(li, p));
            ctx.fill_path(&path);
        }
    };
    if let Some(t) = persp.filter(|t| t.depth > 0.0) {
        for it in &items {
            let (run, ps) = (it.run, it.state);
            if !ps.visible || ps.opacity <= 0.001 || run.alpha <= 0.0 || run.color.a == 0 {
                continue;
            }
            let path = warp_path(&it.path, tol, seg, &|p| flat(it.line, p));
            let side = t.side.unwrap_or(run.color);
            crate::legacy3d::draw_sides(ctx, &path, &t.frame, t.depth, m * Affine::translate(ps.offset), side, &t.lit);
        }
    }
    for d in l.decos.iter().filter(|d| d.behind) {
        deco(ctx, d);
    }
    for it in &items {
        let (run, ps) = (it.run, it.state);
        if !ps.visible || ps.opacity <= 0.001 {
            continue;
        }
        let alpha = run.alpha * ps.opacity;
        if (alpha <= 0.0 || run.color.a == 0) && run.outline.is_none() {
            continue;
        }
        let path = warp_path(&it.path, tol, seg, &|p| map(it.line, p));
        ctx.set_transform(m * Affine::translate(ps.offset));
        let grad = run.gradient.as_ref().filter(|g| !g.stops.is_empty());
        if let Some(g) = grad
            && alpha > 0.0
        {
            // Laid out over the line's unwarped text, as unwarped text, then carried through the
            // warp around this glyph (the warp is not affine: a local linearisation).
            let bounds = l.lines.get(it.line).and_then(line_bounds).unwrap_or(tr);
            let paint = text_gradient(g, bounds, alpha);
            ctx.set_paint(warp_paint(paint, it.path.bounding_box(), &|p| map(it.line, p)));
            ctx.fill_path(&path);
        } else if alpha > 0.0 && run.color.a > 0 {
            ctx.set_paint(color(run.color, alpha));
            ctx.fill_path(&path);
            if run.fake_bold {
                ctx.set_stroke(kurbo::Stroke::new(run.size * 0.025).with_join(kurbo::Join::Round));
                ctx.stroke_path(&path);
            }
        }
        if let Some((oc, ow)) = run.outline {
            ctx.set_paint(color(oc, ps.opacity));
            ctx.set_stroke(crate::text_draw::outline_stroke(&path, ow, &run.outline_dash));
            ctx.stroke_path(&path);
        }
    }
    for d in l.decos.iter().filter(|d| !d.behind) {
        deco(ctx, d);
    }
    ctx.set_fill_rule(peniko::Fill::NonZero);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn warp_paint_follows_an_affine_warp_exactly() {
        // Vertical gradient from y=0 to y=10; the warp shears and scales, so a point keeps the
        // colour of its pre-warp position.
        let f = |p: Point| Point::new(2.0 * p.x + 0.5 * p.y + 3.0, 3.0 * p.y - 4.0);
        let paint = Paint::Linear { start: Point::new(0.0, 0.0), end: Point::new(0.0, 10.0), stops: Vec::new() };
        let Paint::Linear { start, end, .. } = warp_paint(paint, Rect::new(2.0, 2.0, 6.0, 8.0), &f) else {
            panic!("not linear");
        };
        let t = |q: Point| {
            let (dx, dy) = (end.x - start.x, end.y - start.y);
            ((q.x - start.x) * dx + (q.y - start.y) * dy) / (dx * dx + dy * dy)
        };
        for p in [Point::new(0.0, 0.0), Point::new(4.0, 5.0), Point::new(-3.0, 10.0), Point::new(7.0, 2.5)] {
            assert!((t(f(p)) - p.y / 10.0).abs() < 1e-9, "{p:?}");
        }
        // A degenerate warp leaves the paint as it was.
        let paint = Paint::Linear { start: Point::new(0.0, 0.0), end: Point::new(0.0, 10.0), stops: Vec::new() };
        assert!(matches!(warp_paint(paint, Rect::new(0.0, 0.0, 1.0, 1.0), &|_| Point::ZERO), Paint::Linear { end, .. } if end.y == 10.0));
    }

    #[test]
    fn warp_path_subdivides_and_maps_every_point() {
        let mut p = BezPath::new();
        p.move_to((0.0, 0.0));
        p.line_to((10.0, 0.0));
        p.line_to((10.0, 10.0));
        p.close_path();
        let out = warp_path(&p, 0.01, 1.0, &|q| Point::new(q.x, q.y + q.x * q.x * 0.01));
        // 10 + 10 + ~15 pieces of at most 1 pt.
        let n = out.elements().len();
        assert!(n > 30, "{n}");
        // The first edge is bent onto the parabola.
        let mid = out.elements().iter().find_map(|e| if let PathEl::LineTo(q) = e { (q.x == 5.0).then_some(*q) } else { None });
        assert_eq!(mid, Some(Point::new(5.0, 0.25)));
        // A huge path with a tiny segment length stays bounded.
        let mut big = BezPath::new();
        big.move_to((0.0, 0.0));
        for i in 0..1000 {
            big.line_to((1e6 * (i % 2) as f64, i as f64));
        }
        let out = warp_path(&big, 0.01, 1e-3, &|q| q);
        assert!(out.elements().len() <= MAX_POINTS + 2);
    }
}
