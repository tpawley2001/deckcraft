//! Radar charts: one spoke per category, the value axis running up the first spoke, a polygon
//! of gridlines per major unit and each series a closed polygon (filled for a filled radar).

use crate::canvas::Canvas;
use deckcraft_color::Rgba;
use deckcraft_model::chart::{Chart, ChartType};
use deckcraft_model::resolve::Ctx;
use deckcraft_model::text::{Align, Anchor};
use kurbo::{Affine, BezPath, Point, Rect, Shape as _};

use crate::chart::{
    ChartPen, IMPLICIT_LINE, automatic_marker_symbol, axis_label_extent, chart_line, draw_marker, label, marker_paint, series_fill, series_line,
    series_line_hidden,
};
use crate::color;

/// The point at `frac` of the radius along spoke `i` of `n` (the first spoke points up).
fn spoke(cen: Point, r: f64, i: usize, n: usize, frac: f64) -> Point {
    let a = -std::f64::consts::FRAC_PI_2 + std::f64::consts::TAU * i as f64 / n.max(1) as f64;
    Point::new(cen.x + r * frac * a.cos(), cen.y + r * frac * a.sin())
}

/// The gap PowerPoint leaves between a ring vertex and its category label's line box, in ems.
/// Measured on PowerPoint's PDF export with 18 pt labels: about 8.3 pt from the outer ring's top
/// to the top label's glyphs (whose line box reaches about 3.8 pt lower) and about 4.3 pt beside
/// the side vertices.
const CATEGORY_LABEL_GAP: f64 = 0.25;

/// Below this share of the radius a spoke counts as vertical (or horizontal): its label is
/// centred on it across that direction.
const STRAIGHT: f64 = 0.05;

/// A category label's box of `w` x `h` relative to its vertex at the end of the unit direction
/// `d`: set `gap` out along the spoke, centred across a straight spoke, otherwise on the far side.
fn label_offset(d: (f64, f64), w: f64, h: f64, gap: f64) -> Rect {
    let (px, py) = (d.0 * gap, d.1 * gap);
    let x0 = if d.0.abs() < STRAIGHT {
        px - w / 2.0
    } else if d.0 > 0.0 {
        px
    } else {
        px - w
    };
    let y0 = if d.1.abs() < STRAIGHT {
        py - h / 2.0
    } else if d.1 > 0.0 {
        py
    } else {
        py - h
    };
    Rect::new(x0, y0, x0 + w, y0 + h)
}

/// The largest radius that keeps the rings, the category labels (`labels`: each spoke's unit
/// direction and its label's offset box) and the top value label (`top_room` above the outer
/// ring) inside `area` around its centre.
fn fit_radius(area: Rect, labels: &[((f64, f64), Rect)], top_room: f64) -> f64 {
    let cen = area.center();
    let mut r = (area.width().min(area.height()) / 2.0).min(cen.y - area.y0 - top_room.max(0.0));
    for (d, b) in labels {
        // Each edge of the box moves with the radius along its direction; keep it in the area.
        if d.0 < -STRAIGHT {
            r = r.min((cen.x + b.x0 - area.x0) / -d.0);
        }
        if d.0 > STRAIGHT {
            r = r.min((area.x1 - cen.x - b.x1) / d.0);
        }
        if d.1 < -STRAIGHT {
            r = r.min((cen.y + b.y0 - area.y0) / -d.1);
        }
        if d.1 > STRAIGHT {
            r = r.min((area.y1 - cen.y - b.y1) / d.1);
        }
    }
    r
}

pub fn draw(ctx: &mut dyn Canvas, rctx: &Ctx, c: &Chart, m: Affine, area: Rect, base: f64, text_col: Rgba) {
    let n = c.categories.len().max(c.series.iter().map(|s| s.values.len()).max().unwrap_or(0));
    if n < 3 {
        // Fewer than three spokes make no polygon; PowerPoint draws a line, we draw nothing.
        return;
    }
    // Rings take the value axis' gridline format and spokes the category axis', else the line
    // PowerPoint gives an unformatted chart (868686 when imported without formatting).
    let fallback = if c.implicit_format { IMPLICIT_LINE } else { (Rgba::rgb(0xD9, 0xD9, 0xD9), 0.75) };
    let ring_line = chart_line(rctx, c.gridline_line.as_ref(), fallback);
    let spoke_line = chart_line(rctx, c.cat_gridline_line.as_ref(), fallback);
    let (min, max, step) = c.axis_scale(false, 5).unwrap_or((0.0, 1.0, 0.2));
    let span = crate::chart::positive_span(max - min);
    let ticks = if step > 0.0 { (((max - min) / step).round() as i64).clamp(1, 20) } else { 1 };
    let cen = area.center();
    // The radius leaves just the room the category labels take (their measured boxes, a small gap
    // out from each vertex) and half the top value label above the outer ring.
    let gap = base * CATEGORY_LABEL_GAP;
    let unit = |i: usize| {
        let q = spoke(Point::ZERO, 1.0, i, n, 1.0);
        (q.x, q.y)
    };
    let names: Vec<(usize, String, Rect)> = (0..n.min(c.categories.len()))
        .map(|i| {
            let name = c.category_label(i);
            let (w, h) = axis_label_extent(rctx, &name, base, &Default::default());
            (i, name, label_offset(unit(i), w, h, gap))
        })
        .collect();
    let top_room = if c.y_hidden {
        0.0
    } else {
        (0..=ticks)
            .map(|k| axis_label_extent(rctx, &c.axis_label(false, min + step * k as f64), base * 0.9, &Default::default()).1 / 2.0)
            .fold(0.0, f64::max)
    };
    let boxes: Vec<((f64, f64), Rect)> = names.iter().map(|(i, _, b)| (unit(*i), *b)).collect();
    let r = fit_radius(area, &boxes, top_room).max(base);
    ctx.set_transform(m);
    if let (true, Some(pen)) = (c.gridlines, ring_line) {
        ctx.set_paint(color(pen.col, 1.0));
        for k in 1..=ticks {
            let frac = k as f64 / ticks as f64;
            let mut p = BezPath::new();
            for i in 0..n {
                let q = spoke(cen, r, i, n, frac);
                if i == 0 { p.move_to(q) } else { p.line_to(q) }
            }
            p.close_path();
            ctx.set_stroke(crate::chart::dashed_stroke(kurbo::Stroke::new(pen.width), pen.dash, &p));
            ctx.stroke_path(&p);
        }
    }
    if let Some(ChartPen { col, width, dash }) = spoke_line {
        for i in 0..n {
            let mut p = BezPath::new();
            p.move_to(cen);
            p.line_to(spoke(cen, r, i, n, 1.0));
            ctx.set_transform(m);
            ctx.set_stroke(crate::chart::dashed_stroke(kurbo::Stroke::new(width), dash, &p));
            ctx.set_paint(color(col, 1.0));
            ctx.stroke_path(&p);
        }
    }
    for (i, name, b) in &names {
        let d = unit(*i);
        let q = spoke(cen, r, *i, n, 1.0);
        let align = if d.0.abs() < STRAIGHT {
            Align::Center
        } else if d.0 > 0.0 {
            Align::Left
        } else {
            Align::Right
        };
        // A little spare width on the side away from the ring, so the measured text never wraps.
        let spare = base;
        let (x0, x1) = match align {
            Align::Left => (q.x + b.x0, q.x + b.x1 + spare),
            Align::Right => (q.x + b.x0 - spare, q.x + b.x1),
            _ => (q.x + b.x0 - spare / 2.0, q.x + b.x1 + spare / 2.0),
        };
        label(
            ctx,
            rctx,
            m,
            name,
            Rect::new(x0, q.y + b.y0, x1, q.y + b.y1),
            crate::chart::LabelStyle { size: base, align, anchor: Anchor::Middle, col: text_col, bold: false },
        );
    }
    // Value labels up the first spoke.
    if !c.y_hidden {
        for k in 0..=ticks {
            let v = min + step * k as f64;
            let q = spoke(cen, r, 0, n, k as f64 / ticks as f64);
            let t = c.axis_label(false, v);
            let w = t.chars().count() as f64 * base * 0.55 + base * 0.4;
            label(
                ctx,
                rctx,
                m,
                &t,
                Rect::new(q.x - w - base * 0.3, q.y - base * 0.6, q.x - base * 0.3, q.y + base * 0.6),
                crate::chart::LabelStyle { size: base * 0.9, align: Align::Right, anchor: Anchor::Middle, col: text_col, bold: false },
            );
        }
    }
    let filled = c.kind == ChartType::FilledRadar;
    for (si, s) in c.series.iter().enumerate() {
        let pts: Vec<Point> = (0..n)
            .map(|i| {
                let v = s.values.get(i).copied().flatten().unwrap_or(min);
                spoke(cen, r, i, n, ((v - min) / span).clamp(0.0, 1.2))
            })
            .collect();
        let mut p = BezPath::new();
        for (i, q) in pts.iter().enumerate() {
            if i == 0 { p.move_to(*q) } else { p.line_to(*q) }
        }
        p.close_path();
        ctx.set_transform(m);
        if filled {
            ctx.set_paint(color(series_fill(rctx, c, si, Some(s)), 0.75));
            ctx.fill_path(&p);
        } else {
            let col = series_line(rctx, c, si, s);
            let lw = s.line.as_ref().and_then(|l| l.width).filter(|w| w.is_finite() && *w > 0.0).unwrap_or(2.25).clamp(0.25, 20.0);
            ctx.set_paint(color(col, 1.0));
            ctx.set_stroke(crate::chart::series_line_stroke(s.line.as_ref(), kurbo::Stroke::new(lw).with_join(kurbo::Join::Round), &p));
            ctx.stroke_path(&p);
            if c.kind == ChartType::RadarMarkers {
                // Lines with markers: the automatic marker at every point, as a line chart's.
                let symbol = s.marker.as_deref().filter(|s| *s != "auto").unwrap_or(automatic_marker_symbol(si));
                let size = s.marker_size.filter(|v| v.is_finite()).unwrap_or(7.0).clamp(2.0, 72.0);
                let paint = marker_paint(rctx, s.marker_fill.as_ref(), s.marker_line.as_ref(), col, lw, series_line_hidden(s));
                for q in &pts {
                    draw_marker(ctx, *q, symbol, size, &paint, m);
                }
            } else if s.marker.as_deref().is_some_and(|sym| sym != "none" && sym != "auto") {
                for q in &pts {
                    ctx.fill_path(&kurbo::Circle::new(*q, 3.5).to_path(0.1));
                }
            }
        }
        if c.series_data_labels(s) {
            for (i, q) in pts.iter().enumerate() {
                if let Some(v) = s.values.get(i).copied().flatten() {
                    let t = c.point_data_label(s, i, v);
                    label(
                        ctx,
                        rctx,
                        m,
                        &t,
                        Rect::new(q.x - 40.0, q.y - base * 1.4, q.x + 40.0, q.y - base * 0.2),
                        crate::chart::LabelStyle { size: base * 0.9, align: Align::Center, anchor: Anchor::Bottom, col: text_col, bold: false },
                    );
                }
            }
        }
    }
}

/// A stock chart's marks at one category: the high-low line, then the up/down bar between the
/// first (open) and last (close) series, else a dash at the close.
#[allow(clippy::too_many_arguments)]
pub fn stock_marks(ctx: &mut dyn Canvas, rctx: &Ctx, c: &Chart, m: Affine, x: f64, band: f64, i: usize, to_y: &dyn Fn(f64) -> f64) {
    let vals: Vec<f64> = c.series.iter().filter_map(|s| s.values.get(i).copied().flatten()).collect();
    if vals.len() < 2 {
        return;
    }
    let hi = vals.iter().copied().fold(f64::MIN, f64::max);
    let lo = vals.iter().copied().fold(f64::MAX, f64::min);
    let ink = Rgba::rgb(0x40, 0x40, 0x40);
    ctx.set_transform(m);
    ctx.set_paint(color(ink, 1.0));
    ctx.set_stroke(kurbo::Stroke::new(1.0));
    let mut p = BezPath::new();
    p.move_to((x, to_y(hi)));
    p.line_to((x, to_y(lo)));
    ctx.stroke_path(&p);
    let open = c.series.first().and_then(|s| s.values.get(i).copied().flatten());
    let close = c.series.last().and_then(|s| s.values.get(i).copied().flatten());
    if c.up_down_bars && c.series.len() >= 4 {
        let (Some(o), Some(cl)) = (open, close) else { return };
        let w = band * 0.4;
        let (y0, y1) = (to_y(o.max(cl)), to_y(o.min(cl)));
        let r = Rect::new(x - w / 2.0, y0, x + w / 2.0, y1.max(y0 + 1.0));
        // PowerPoint's default: white when the price rose, dark when it fell.
        ctx.set_paint(color(if cl >= o { Rgba::WHITE } else { ink }, 1.0));
        ctx.fill_rect(&r);
        ctx.set_paint(color(ink, 1.0));
        ctx.stroke_path(&r.to_path(0.1));
        return;
    }
    if let Some(cl) = close {
        let col = c.series.last().map(|s| series_line(rctx, c, c.series.len() - 1, s)).unwrap_or(ink);
        let y = to_y(cl);
        let mut d = BezPath::new();
        d.move_to((x - band * 0.12, y));
        d.line_to((x + band * 0.12, y));
        ctx.set_paint(color(col, 1.0));
        ctx.set_stroke(kurbo::Stroke::new(2.5));
        ctx.stroke_path(&d);
    }
}
