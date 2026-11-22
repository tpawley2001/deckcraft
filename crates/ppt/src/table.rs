//! Tables. A `.ppt` table is an OfficeArt group whose `tableProperties` ([MS-ODRAW] 2.3.4.36)
//! has `fIsTable` set: its cells are rectangles laid out on a grid, its borders are line shapes
//! along the cell edges, and `tableRowProperties` (2.3.4.37) holds each row's minimum height,
//! which sets the row's height over the cell rectangles' (the renderer grows a row to its text).
//! A group that is not a clean grid stays a group.

use deckcraft_model::table::Row;
use deckcraft_model::text::BodyProps;
use deckcraft_model::{Cell, Line, Table};

use super::{Ctx, EMU, MU, Map, Scope, TextContext};
use crate::draw::{RawShape, prop};

/// Edges closer than this (points) are the same edge.
const SNAP: f64 = 0.5;
/// The most rows, columns and cells a table may have.
const MAX_SIDE: usize = 1000;
const MAX_CELLS: usize = 100_000;
/// `msosptLine`.
const LINE: u16 = 20;
/// `msosptRectangle`.
const RECTANGLE: u16 = 1;

/// `TABLEFLAGS` ([MS-ODRAW] 2.2.59).
const IS_TABLE: u32 = 1;
const IS_TABLE_RTL: u32 = 4;

/// Whether a group's properties mark it as a table.
pub(super) fn is_table(raw: &RawShape) -> bool {
    raw.props.get(prop::TABLE_PROPERTIES).is_some_and(|f| f & IS_TABLE != 0)
}

/// A box in slide points: left, top, right, bottom.
#[derive(Clone, Copy, Debug)]
struct Rect {
    l: f64,
    t: f64,
    r: f64,
    b: f64,
}

fn rect(raw: &RawShape, m: Map) -> Option<Rect> {
    let a = raw.anchor?;
    let (x1, x2) = (a.left * m.sx + m.ox, a.right * m.sx + m.ox);
    let (y1, y2) = (a.top * m.sy + m.oy, a.bottom * m.sy + m.oy);
    [x1, x2, y1, y2].iter().all(|v| v.is_finite()).then(|| Rect { l: x1.min(x2), t: y1.min(y2), r: x1.max(x2), b: y1.max(y2) })
}

/// The distinct values of `v`, sorted, with values closer than [`SNAP`] merged.
fn edges(mut v: Vec<f64>) -> Vec<f64> {
    v.sort_by(f64::total_cmp);
    let mut out: Vec<f64> = vec![];
    for x in v {
        if out.last().is_none_or(|l| x - l >= SNAP) {
            out.push(x);
        }
    }
    out
}

/// The index of the edge at `x`.
fn edge_at(edges: &[f64], x: f64) -> Option<usize> {
    edges.iter().position(|e| (e - x).abs() < SNAP)
}

/// One cell shape's place on the grid: first row and column, rows and columns covered.
#[derive(Clone, Copy)]
struct Placed {
    r: usize,
    c: usize,
    rs: usize,
    cs: usize,
}

impl<'a> Ctx<'a> {
    /// The table a table group holds, or `None` when it is not a clean grid (the caller then
    /// imports it as a group). `inner` maps the children to slide points.
    pub(super) fn table(&mut self, raw: &RawShape<'a>, scope: &Scope, inner: Map, rot: f64) -> Option<Table> {
        if rot.rem_euclid(360.0).abs() > f64::EPSILON || raw.flip_h || raw.flip_v {
            return None;
        }
        let mut cells: Vec<(&RawShape<'a>, Rect)> = vec![];
        let mut lines: Vec<(&RawShape<'a>, Rect)> = vec![];
        for c in raw.children.iter().filter(|c| !c.deleted) {
            if c.is_group || c.props.get(prop::PIB).is_some_and(|i| i > 0) {
                return None;
            }
            let r = rect(c, inner)?;
            match c.shape_type {
                LINE => lines.push((c, r)),
                RECTANGLE => cells.push((c, r)),
                _ => return None,
            }
        }
        if cells.is_empty() || cells.len() > MAX_CELLS {
            return None;
        }
        let xs = edges(cells.iter().flat_map(|(_, r)| [r.l, r.r]).collect());
        let ys = edges(cells.iter().flat_map(|(_, r)| [r.t, r.b]).collect());
        let (nc, nr) = (xs.len().checked_sub(1)?, ys.len().checked_sub(1)?);
        if nc == 0 || nr == 0 || nc > MAX_SIDE || nr > MAX_SIDE || nc.checked_mul(nr)? > MAX_CELLS {
            return None;
        }

        // Place each cell shape; a grid cell claimed twice means the shapes overlap.
        let mut owner: Vec<Option<usize>> = vec![None; nr * nc];
        let mut placed = Vec::with_capacity(cells.len());
        for (i, (_, r)) in cells.iter().enumerate() {
            let (c0, c1) = (edge_at(&xs, r.l)?, edge_at(&xs, r.r)?);
            let (r0, r1) = (edge_at(&ys, r.t)?, edge_at(&ys, r.b)?);
            if c1 <= c0 || r1 <= r0 {
                return None;
            }
            for row in r0..r1 {
                for col in c0..c1 {
                    let slot = owner.get_mut(row * nc + col)?;
                    if slot.is_some() {
                        return None;
                    }
                    *slot = Some(i);
                }
            }
            placed.push(Placed { r: r0, c: c0, rs: r1 - r0, cs: c1 - c0 });
        }

        let mins = row_minimums(raw, nr);
        let mut t = Table {
            cols: xs.windows(2).map(|w| w.get(1).zip(w.first()).map_or(0.0, |(b, a)| b - a)).collect(),
            rows: ys
                .windows(2)
                .enumerate()
                .map(|(i, w)| {
                    let grid = w.get(1).zip(w.first()).map_or(0.0, |(b, a)| b - a);
                    // PowerPoint draws a row at its stored height (grown to its text by the
                    // renderer), not the cell rectangles' height, which may be stale. Without a
                    // stored height, or with one under a point, the grid's height stands.
                    let height = mins.as_ref().and_then(|m| m.get(i)).copied().filter(|&h| h >= 1.0).unwrap_or(grid);
                    Row { height, cells: (0..nc).map(|_| Cell::new("")).collect(), id: None }
                })
                .collect(),
            // A .ppt table carries its formatting on its cells: no table style.
            style: "none".into(),
            first_row: false,
            band_row: false,
            rtl: (raw.props.get(prop::TABLE_PROPERTIES).unwrap_or(0) & IS_TABLE_RTL != 0).then_some(true),
            ..Default::default()
        };

        for (&(shape, _), p) in cells.iter().zip(&placed) {
            let cell = self.cell(shape, scope, p);
            for row in p.r..p.r + p.rs {
                for col in p.c..p.c + p.cs {
                    if let Some(c) = t.cell_mut(row, col) {
                        c.h_merge = col > p.c;
                        c.v_merge = row > p.r;
                    }
                }
            }
            if let Some(c) = t.cell_mut(p.r, p.c) {
                *c = cell;
            }
        }

        for (shape, r) in &lines {
            let mut props = self.props_of(shape, false);
            if self.own_line_colour(shape).is_none() {
                // Table border lines use lineColor's black property default, not the drawing
                // defaults for newly drawn shapes.
                props.set(prop::LINE_COLOR, 0);
            }
            let line = self.line(&props, scope);
            border(&mut t, &owner, &placed, (&xs, &ys), r, &line);
        }
        Some(t)
    }

    /// One cell from its shape: text, fill, margins and text anchor.
    fn cell(&mut self, shape: &RawShape<'a>, scope: &Scope, p: &Placed) -> Cell {
        let props = self.cell_props(shape);
        let mut cell = Cell::new("");
        cell.grid_span = u32::try_from(p.cs).unwrap_or(1);
        cell.row_span = u32::try_from(p.rs).unwrap_or(1);
        let size = shape.anchor.map(|a| (a.right - a.left, a.bottom - a.top));
        cell.fill = self.fill(&props, scope, false, size);
        if let Some(block) = self.text_block(shape, scope) {
            let mut body = self.text_body(&block, scope, &props, true, TextContext::TableCell);
            cell.anchor = body.body.anchor;
            cell.vertical = body.body.vert;
            // MSOANCHOR *Centered values also centre the text block between the insets. A cell
            // storing no anchorText (itself or through its master shape) keeps no flag of its own.
            let master = self.master_shape(shape);
            let stores = shape.props.get(prop::ANCHOR_TEXT).is_some() || master.is_some_and(|m| m.get(prop::ANCHOR_TEXT).is_some());
            cell.anchor_ctr = if stores { body.body.anchor_ctr } else { None };
            body.body = BodyProps::default();
            cell.text = body;
        }
        let ids = [prop::TEXT_LEFT, prop::TEXT_RIGHT, prop::TEXT_TOP, prop::TEXT_BOTTOM];
        if ids.iter().any(|&id| props.get(id).is_some()) {
            let defaults = [7.2, 7.2, 3.6, 3.6];
            let mut m = defaults;
            for (out, (&id, d)) in m.iter_mut().zip(ids.iter().zip(defaults)) {
                *out = props.get(id).map_or(d, |v| f64::from(v as i32) / EMU).max(0.0);
            }
            cell.margins = Some(m);
        }
        cell
    }
}

/// The minimum row heights in points, when `tableRowProperties` has one per row.
fn row_minimums(raw: &RawShape, rows: usize) -> Option<Vec<f64>> {
    let (size, body) = raw.props.array(prop::TABLE_ROW_PROPERTIES)?;
    if size != 4 {
        return None;
    }
    let v: Vec<f64> = body
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f64::from(i32::from_le_bytes(*b)) / MU)
        .map(|h| if h.is_finite() { h.max(0.0) } else { 0.0 })
        .collect();
    (v.len() == rows).then_some(v)
}

/// Give `line` to every cell edge it lies along, on the cells on both sides of the edge.
fn border(t: &mut Table, owner: &[Option<usize>], placed: &[Placed], (xs, ys): (&[f64], &[f64]), r: &Rect, line: &Line) {
    let nc = xs.len().saturating_sub(1);
    let nr = ys.len().saturating_sub(1);
    // Sides: left, right, top, bottom.
    let mut set = |row: usize, col: usize, side: usize| {
        let Some(p) = owner.get(row * nc + col).copied().flatten().and_then(|i| placed.get(i)) else { return };
        // Only an edge of the (merged) cell, not a line through its middle.
        let on_edge = match side {
            0 => col == p.c,
            1 => col + 1 == p.c + p.cs,
            2 => row == p.r,
            _ => row + 1 == p.r + p.rs,
        };
        if on_edge && let Some(slot) = t.cell_mut(p.r, p.c).and_then(|c| c.borders.get_mut(side)) {
            *slot = Some(line.clone());
        }
    };
    let within = |a: f64, b: f64, lo: f64, hi: f64| a >= lo - SNAP && b <= hi + SNAP;
    if r.b - r.t < SNAP {
        // Horizontal: the cells above and below each column it spans.
        let Some(i) = edge_at(ys, (r.t + r.b) / 2.0) else { return };
        for col in 0..nc {
            let (Some(&a), Some(&b)) = (xs.get(col), xs.get(col + 1)) else { continue };
            if within(a, b, r.l, r.r) {
                if i > 0 {
                    set(i - 1, col, 3);
                }
                if i < nr {
                    set(i, col, 2);
                }
            }
        }
    } else if r.r - r.l < SNAP {
        // Vertical: the cells left and right of each row it spans.
        let Some(j) = edge_at(xs, (r.l + r.r) / 2.0) else { return };
        for row in 0..nr {
            let (Some(&a), Some(&b)) = (ys.get(row), ys.get(row + 1)) else { continue };
            if within(a, b, r.t, r.b) {
                if j > 0 {
                    set(row, j - 1, 1);
                }
                if j < nc {
                    set(row, j, 0);
                }
            }
        }
    }
}
