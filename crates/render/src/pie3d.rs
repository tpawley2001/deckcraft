//! 3-D pie charts (`c:pie3DChart`, ECMA-376 §21.2.2.141): the pie is a disc tilted back by the
//! view's `c:rotX` (§21.2.2.228), its top face in the slice colours and its side wall shaded darker,
//! lighter on the left and darker on the right. `c:rotY` turns where the first slice starts.

use std::f64::consts::{FRAC_PI_2, PI, TAU};

use crate::canvas::Canvas;
use deckcraft_color::Rgba;
use deckcraft_model::chart::Chart;
use deckcraft_model::resolve::Ctx;
use deckcraft_model::text::{Align, Anchor};
use kurbo::{Affine, BezPath, Point, Rect};

use crate::chart::{LabelStyle, pie_explosion, pie_slice_color};
use crate::chart3d::shade;
use crate::color;

/// The disc's shape on the page for a tilt of `rot_x` degrees, as fractions of its radius: the
/// top face's half-height and the side wall's depth. Measured on PowerPoint at a 30 degree tilt:
/// the top face is 0.472 and the wall 0.114 of the pie's width (perspective flattens the top a
/// little below sin 30); the wall thins with the cosine of the tilt.
pub(crate) fn disc_proportions(rot_x: f64) -> (f64, f64) {
    let t = if rot_x.is_finite() { rot_x.abs().clamp(10.0, 90.0) } else { 30.0 }.to_radians();
    let top = t.sin().powf(1.08);
    let wall = 0.228 * t.cos() / 30f64.to_radians().cos();
    (top, wall)
}

/// How dark the side wall is at angle `a` round the disc (0 at the right, `PI / 2` at the front):
/// 0.55 of the face at the front, lighter to the left and darker to the right.
fn wall_shade(a: f64) -> f64 {
    -(0.45 + 0.17 * a.cos())
}

/// One visible piece of side wall, drawn back to front.
struct Wall {
    depth: f64,
    path: BezPath,
    col: Rgba,
}

pub(crate) fn draw(ctx: &mut dyn Canvas, rctx: &Ctx, c: &Chart, m: Affine, area: Rect, base: f64, text_col: Rgba) {
    let Some(s) = c.series.first() else { return };
    let vals: Vec<f64> = s.values.iter().map(|v| v.unwrap_or(0.0).max(0.0)).collect();
    let total: f64 = vals.iter().sum();
    if total <= 0.0 || !total.is_finite() {
        return;
    }
    let view = c.view3d.clone().unwrap_or_default();
    let (k, hk) = disc_proportions(view.rot_x);
    let max_e = (0..vals.len()).map(|i| pie_explosion(s, i)).fold(0.0, f64::max);
    // The radius that fits the pie, its pulled-out slices and its wall into the plot.
    let r = (area.width() / 2.0).min(area.height() / (2.0 * k + hk / (1.0 + max_e))) * 0.95 / (1.0 + max_e);
    if r <= 0.0 || !r.is_finite() {
        return;
    }
    let (ry, h) = (k * r, hk * r);
    // Centre the whole solid (top face and wall) in the plot.
    let cen = Point::new(area.center().x, area.center().y - h / 2.0);
    let rot = if view.rot_y.is_finite() { view.rot_y.to_radians() } else { 0.0 };
    let n = vals.len();
    let mut slices = Vec::with_capacity(n);
    let mut a0 = -FRAC_PI_2 + rot;
    for (i, v) in vals.iter().enumerate() {
        let sweep = v / total * TAU;
        let mid = a0 + sweep / 2.0;
        let off = pie_explosion(s, i) * r;
        slices.push((a0, sweep, Point::new(cen.x + off * mid.cos(), cen.y + off * k * mid.sin())));
        a0 += sweep;
    }
    let mut walls = vec![];
    for (i, &(a0, sweep, sc)) in slices.iter().enumerate() {
        if sweep <= 0.0 {
            continue;
        }
        let col = pie_slice_color(rctx, c, s, i);
        let at = |a: f64| Point::new(sc.x + r * a.cos(), sc.y + ry * a.sin());
        let down = |p: Point| Point::new(p.x, p.y + h);
        // The rim's side wall where it faces the front (angles 0..PI, mod a turn).
        let a1 = a0 + sweep;
        let first_turn = (a0 / TAU).floor() as i64;
        for turn in first_turn..=first_turn + 1 {
            let (lo, hi) = (a0.max(turn as f64 * TAU), a1.min(turn as f64 * TAU + PI));
            if hi <= lo {
                continue;
            }
            // Thin strips, each shaded for its angle, overlapping a little so no seams show.
            let steps = ((hi - lo) / 3f64.to_radians()).ceil().max(1.0) as usize;
            let step = (hi - lo) / steps as f64;
            for j in 0..steps {
                let p = lo + step * j as f64;
                let q = (p + step * 1.5).min(hi);
                let mut path = BezPath::new();
                path.move_to(at(p));
                path.extend(kurbo::Arc::new(sc, (r, ry), p, q - p, 0.0).append_iter(0.1));
                path.line_to(down(at(q)));
                path.extend(kurbo::Arc::new(down(sc), (r, ry), q, p - q, 0.0).append_iter(0.1));
                path.close_path();
                let a = (p + q) / 2.0;
                walls.push(Wall { depth: sc.y + ry * a.sin(), path, col: shade(col, wall_shade(a)) });
            }
        }
        // The cut faces, where a pulled-out slice or its neighbour leaves a gap.
        if sweep >= TAU - 1e-9 {
            continue;
        }
        let pulled = |j: usize| pie_explosion(s, j) > 0.0;
        let (prev, next) = ((i + n - 1) % n, (i + 1) % n);
        for (edge, facing, open) in [(a0, -a0.cos(), pulled(i) || pulled(prev)), (a1, a1.cos(), pulled(i) || pulled(next))] {
            if !open || facing <= 0.0 {
                continue;
            }
            let mut path = BezPath::new();
            path.move_to(sc);
            path.line_to(at(edge));
            path.line_to(down(at(edge)));
            path.line_to(down(sc));
            path.close_path();
            walls.push(Wall { depth: sc.y + ry * 0.5 * edge.sin(), path, col: shade(col, -0.35) });
        }
    }
    walls.sort_by(|a, b| a.depth.total_cmp(&b.depth));
    ctx.set_transform(m);
    for w in &walls {
        ctx.set_paint(color(w.col, 1.0));
        ctx.fill_path(&w.path);
    }
    // The top faces, over every wall.
    for (i, &(a0, sweep, sc)) in slices.iter().enumerate() {
        if sweep <= 0.0 {
            continue;
        }
        let mut p = BezPath::new();
        p.move_to(sc);
        p.line_to(Point::new(sc.x + r * a0.cos(), sc.y + ry * a0.sin()));
        p.extend(kurbo::Arc::new(sc, (r, ry), a0, sweep, 0.0).append_iter(0.1));
        p.close_path();
        ctx.set_transform(m);
        ctx.set_paint(color(pie_slice_color(rctx, c, s, i), 1.0));
        ctx.fill_path(&p);
        ctx.set_paint(color(Rgba::WHITE, 1.0));
        ctx.set_stroke(kurbo::Stroke::new(1.0));
        ctx.stroke_path(&p);
    }
    if !c.series_data_labels(s) {
        return;
    }
    for (i, (_, &(a0, sweep, sc))) in vals.iter().zip(&slices).enumerate() {
        let mid = a0 + sweep / 2.0;
        let lp = Point::new(sc.x + r * 0.65 * mid.cos(), sc.y + ry * 0.65 * mid.sin());
        let Some(text) = c.pie_label_text(0, i) else { continue };
        let props = c.series.first().map(crate::chart::data_label_text).unwrap_or_default();
        let h = crate::chart::pie_label_half_height(&text, props.size.filter(|v| v.is_finite()).map_or(base, |v| v.clamp(1.0, 400.0)));
        crate::chart::label_with_axis(
            ctx,
            rctx,
            m,
            &text,
            Rect::new(lp.x - 30.0, lp.y - h, lp.x + 30.0, lp.y + h),
            LabelStyle {
                size: base,
                align: Align::Center,
                anchor: Anchor::Middle,
                col: if c.text_color.is_some() { text_col } else { Rgba::WHITE },
                bold: false,
            },
            &props,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proportions_match_powerpoint_at_thirty_degrees() {
        let (top, wall) = disc_proportions(30.0);
        // As fractions of the width (two radii): 0.472 and 0.114.
        assert!((top / 2.0 - 0.236).abs() < 0.01 && (wall / 2.0 - 0.114).abs() < 0.002, "{top} {wall}");
        let (top, wall) = disc_proportions(f64::NAN);
        assert!(top.is_finite() && wall.is_finite());
        assert!((wall_shade(FRAC_PI_2) + 0.45).abs() < 1e-9 && wall_shade(0.0) < wall_shade(PI));
    }
}
